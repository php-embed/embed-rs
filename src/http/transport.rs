//! How a single request reaches the network.

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::sync::Once;
use std::time::Duration;

use async_trait::async_trait;
use url::Url;

use super::Response;
use crate::errors::EmbedError;

/// The most a text body is read, like the PHP client's limit.
pub(crate) const MAX_BODY: usize = 5_000_000;

/// One `GET` request, after the [`UrlPolicy`](super::UrlPolicy) checked it.
///
/// The [`Crawler`](super::Crawler) follows redirects itself, so a transport sends exactly one
/// request and returns its response, redirect or not.
#[derive(Debug, Clone)]
pub struct Request {
    pub(crate) url: Url,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) addresses: Vec<IpAddr>,
    pub(crate) timeout: Option<Duration>,
    pub(crate) connect_timeout: Duration,
    pub(crate) verify_ssl: bool,
}

impl Request {
    /// The full URL.
    pub fn url(&self) -> &str {
        self.url.as_str()
    }

    /// The parsed URL.
    pub fn uri(&self) -> &Url {
        &self.url
    }

    /// A header's value, ignoring the case of its name.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .rev()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// Whether the header was sent with this value.
    pub fn has_header(&self, name: &str, value: &str) -> bool {
        self.header(name) == Some(value)
    }

    /// Every header, in the order they're sent.
    pub fn headers(&self) -> &[(String, String)] {
        &self.headers
    }

    /// The addresses the connection must use: the ones the policy checked.
    pub fn addresses(&self) -> &[IpAddr] {
        &self.addresses
    }

    /// What is left of the time limit of the whole chain of redirects.
    pub fn timeout(&self) -> Option<Duration> {
        self.timeout
    }

    /// How long to wait for the connection.
    pub fn connect_timeout(&self) -> Duration {
        self.connect_timeout
    }

    /// Whether TLS certificates and host names are checked.
    pub fn verify_ssl(&self) -> bool {
        self.verify_ssl
    }

    /// The host and the socket addresses to pin it to.
    fn pins(&self) -> (String, Vec<SocketAddr>) {
        let host = self
            .url
            .host_str()
            .unwrap_or_default()
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_owned();
        let port = self.url.port_or_known_default().unwrap_or(80);

        (
            host,
            self.addresses.iter().map(|ip| SocketAddr::new(*ip, port)).collect(),
        )
    }
}

/// Sends one request, like the PSR-18 client of the PHP version.
///
/// Embed brings its own, and uses Laravel's HTTP client inside a Laravel Rust application.
/// Write one to send the requests some other way, or to answer them in tests, as
/// [`Fake`](super::Fake) does.
///
/// A transport must connect only to [`Request::addresses`], never resolve the host again, and
/// must not follow redirects.
#[async_trait]
pub trait Transport: Send + Sync + 'static {
    /// Send the request.
    async fn send(&self, request: &Request) -> Result<Response, EmbedError>;
}

/// The transport that sends requests with `reqwest`, pinned to the checked addresses.
#[derive(Debug, Clone, Copy, Default)]
pub struct ReqwestTransport;

#[async_trait]
impl Transport for ReqwestTransport {
    async fn send(&self, request: &Request) -> Result<Response, EmbedError> {
        install_crypto_provider();

        let failed = |error: reqwest::Error| EmbedError::network(request.url(), error.to_string());
        let (host, addresses) = request.pins();

        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .connect_timeout(request.connect_timeout)
            .resolve_to_addrs(&host, &addresses);

        if !request.verify_ssl {
            builder = builder
                .tls_danger_accept_invalid_certs(true)
                .tls_danger_accept_invalid_hostnames(true);
        }

        let mut pending = builder.build().map_err(failed)?.get(request.url());

        if let Some(timeout) = request.timeout {
            pending = pending.timeout(timeout);
        }

        for (name, value) in &request.headers {
            pending = pending.header(name, value);
        }

        let mut sent = pending.send().await.map_err(failed)?;
        let mut response = Response::new(sent.status().as_u16(), request.url.clone());

        for (name, value) in sent.headers() {
            response = response.header(name.as_str(), String::from_utf8_lossy(value.as_bytes()).trim());
        }

        if response.is_text() {
            while let Some(chunk) = sent.chunk().await.map_err(failed)? {
                if !response.push_body(&chunk) {
                    break;
                }
            }
        }

        Ok(response)
    }
}

/// `reqwest` uses rustls without a crypto provider of its own, as Laravel Rust does, so
/// install `ring` unless the application installed one first. Laravel Rust installs the same
/// provider, so both share it in one process.
#[allow(deprecated)]
fn install_crypto_provider() {
    static INSTALL: Once = Once::new();

    INSTALL.call_once(|| {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
    });
}

/// The transport that sends requests through Laravel's HTTP client, so `client::fake()`
/// answers them in tests. Embed uses it on its own inside a Laravel Rust application.
#[cfg(feature = "laravel")]
#[derive(Debug, Clone, Copy, Default)]
pub struct LaravelTransport;

#[cfg(feature = "laravel")]
impl LaravelTransport {
    /// Whether the code runs inside the application, where Laravel's client works.
    pub fn available() -> bool {
        laravel::context::Context::current().is_some()
    }
}

#[cfg(feature = "laravel")]
#[async_trait]
impl Transport for LaravelTransport {
    async fn send(&self, request: &Request) -> Result<Response, EmbedError> {
        use futures_util::StreamExt;
        use laravel::http::client::{self, Client};

        let failed = |error: &dyn std::fmt::Display| EmbedError::network(request.url(), error.to_string());
        let (host, addresses) = request.pins();
        let verify_ssl = request.verify_ssl;

        let mut pending = Client::new()
            .connect_timeout(request.connect_timeout)
            .get(request.url())
            .timeout(request.timeout.unwrap_or(Duration::ZERO))
            .configure_transport(move |transport| {
                let transport = transport
                    .redirect(client::reqwest::redirect::Policy::none())
                    .no_proxy()
                    .resolve_to_addrs(&host, &addresses);

                if verify_ssl {
                    transport
                } else {
                    transport
                        .tls_danger_accept_invalid_certs(true)
                        .tls_danger_accept_invalid_hostnames(true)
                }
            });

        for (name, value) in &request.headers {
            if name.eq_ignore_ascii_case("user-agent") {
                pending = pending.user_agent(value);
            } else {
                pending = pending.header(name, value);
            }
        }

        let streamed = pending.stream().await.map_err(|error| failed(&error))?;
        let mut response = Response::new(streamed.status().as_u16(), request.url.clone());

        for (name, value) in streamed.headers() {
            response = response.header(name.as_str(), String::from_utf8_lossy(value.as_bytes()).trim());
        }

        if response.is_text() {
            let mut chunks = streamed.chunks();

            while let Some(chunk) = chunks.next().await {
                let chunk = chunk.map_err(|error| failed(&error))?;
                if !response.push_body(&chunk) {
                    break;
                }
            }
        }

        Ok(response)
    }
}

impl fmt::Debug for dyn Transport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Transport")
    }
}
