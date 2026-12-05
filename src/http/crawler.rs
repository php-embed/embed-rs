//! Sends Embed's requests through Laravel's HTTP client.

use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

use laravel::http::client::{self, Client};
use laravel::stream::StreamExt;
use url::Url;

use super::{Response, UrlPolicy};
use crate::config::EmbedConfig;
use crate::errors::{BlockReason, EmbedError};

const REDIRECT_STATUSES: [u16; 5] = [301, 302, 303, 307, 308];
const MAX_BODY: usize = 5_000_000;

/// Sends requests like `Embed\Http\Crawler` with its `CurlClient`.
///
/// Every request goes through [Laravel's HTTP client](https://laravel.com/rust/docs/http-client),
/// so `client::fake()` answers them in tests. Redirects are followed by hand: each hop is
/// checked by the [`UrlPolicy`] and its connection pinned to the checked addresses. The
/// timeout covers the whole chain of redirects.
#[derive(Debug, Clone)]
pub struct Crawler {
    config: EmbedConfig,
    policy: UrlPolicy,
    headers: Vec<(String, String)>,
}

impl Crawler {
    /// A crawler with the given configuration and policy.
    pub fn new(config: EmbedConfig, policy: UrlPolicy) -> Self {
        Self {
            headers: vec![
                ("User-Agent".to_owned(), config.user_agent.clone()),
                ("Cache-Control".to_owned(), "max-age=0".to_owned()),
            ],
            config,
            policy,
        }
    }

    /// Send this header with every request, replacing a default one of the same name.
    #[must_use]
    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.retain(|(header, _)| !header.eq_ignore_ascii_case(name));
        self.headers.push((name.to_owned(), value.into()));
        self
    }

    /// The policy every request and redirect must pass.
    pub fn url_policy(&self) -> &UrlPolicy {
        &self.policy
    }

    /// Replace the policy.
    #[must_use]
    pub fn with_url_policy(mut self, policy: UrlPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// `GET` a URL.
    pub async fn get(&self, url: &Url) -> Result<Response, EmbedError> {
        self.get_with(url, &[]).await
    }

    /// `GET` a URL with extra headers, such as an API token or a `Referer`.
    pub async fn get_with(&self, url: &Url, headers: &[(&str, &str)]) -> Result<Response, EmbedError> {
        let mut request_headers = self.headers.clone();

        for (name, value) in headers {
            request_headers.retain(|(header, _)| !header.eq_ignore_ascii_case(name));
            request_headers.push(((*name).to_owned(), (*value).to_owned()));
        }

        let explicit_referer = request_headers
            .iter()
            .any(|(name, value)| name.eq_ignore_ascii_case("referer") && !value.is_empty());
        let deadline = (!self.config.timeout.is_zero()).then(|| Instant::now() + *self.config.timeout);
        let limit = if self.config.max_redirects < 0 {
            50
        } else {
            self.config.max_redirects
        };

        let mut url = url.clone();
        let mut pins = self.policy.validate(&url).await?;
        let mut cookies: Vec<(String, String, String)> = Vec::new();
        let mut followed = 0;

        loop {
            let remaining = match deadline {
                Some(deadline) => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return Err(EmbedError::network(url.as_str(), "Operation timed out"));
                    }
                    Some(left.max(Duration::from_millis(1)))
                }
                None => None,
            };

            let host = url.host_str().unwrap_or_default().to_lowercase();
            let mut hop_headers = request_headers.clone();
            let cookie = cookies
                .iter()
                .filter(|(domain, _, _)| *domain == host)
                .map(|(_, name, value)| format!("{name}={value}"))
                .collect::<Vec<_>>()
                .join("; ");
            if !cookie.is_empty() {
                hop_headers.push(("Cookie".to_owned(), cookie));
            }

            let response = self.send(&url, &hop_headers, &pins, remaining).await?;

            for value in response
                .headers
                .iter()
                .filter(|(name, _)| name == "set-cookie")
                .map(|(_, value)| value)
            {
                if let Some((name, value)) = value.split(';').next().and_then(|pair| pair.split_once('=')) {
                    let name = name.trim().to_owned();
                    cookies.retain(|(domain, cookie, _)| !(*domain == host && *cookie == name));
                    cookies.push((host.clone(), name, value.trim().to_owned()));
                }
            }

            if !self.config.follow_redirects || !REDIRECT_STATUSES.contains(&response.status) {
                return Ok(response);
            }

            if followed >= limit {
                return Err(EmbedError::network(
                    url.as_str(),
                    "Number of redirects hit maximum amount",
                ));
            }

            let location = response
                .headers
                .iter()
                .rev()
                .find(|(name, _)| name == "location")
                .map(|(_, value)| value.trim().to_owned());

            let Some(location) = location.filter(|location| !location.is_empty()) else {
                return Ok(response);
            };

            if location.chars().any(|character| character.is_control()) {
                return Err(EmbedError::blocked(url.as_str(), BlockReason::Redirect));
            }

            let Some(next) = crate::support::resolve_uri(&url, &location) else {
                return Err(EmbedError::blocked(url.as_str(), BlockReason::Redirect));
            };

            if next.host_str().map(str::to_lowercase) != url.host_str().map(str::to_lowercase) {
                request_headers.retain(|(name, _)| {
                    !name.eq_ignore_ascii_case("authorization") && !name.eq_ignore_ascii_case("cookie")
                });
            }

            if !explicit_referer {
                request_headers.retain(|(name, _)| !name.eq_ignore_ascii_case("referer"));
                request_headers.push(("Referer".to_owned(), url.to_string()));
            }

            pins = self.policy.validate(&next).await?;
            url = next;
            followed += 1;
        }
    }

    /// `GET` several URLs at once. The responses keep the order of the URLs.
    ///
    /// Every URL passes the policy before the first request goes out, so one blocked URL
    /// rejects the batch without sending anything, as in PHP.
    pub async fn get_many(&self, urls: &[Url]) -> Result<Vec<Response>, EmbedError> {
        for url in urls {
            self.policy.validate(url).await?;
        }

        let requests: Vec<_> = urls.iter().map(|url| self.get(url)).collect();
        let responses: Vec<Result<Response, EmbedError>> = laravel::stream::iter(requests).buffered(8).collect().await;

        responses.into_iter().collect()
    }

    fn client(&self) -> Client {
        Client::new()
            .connect_timeout(self.config.connect_timeout)
            .user_agent(&self.config.user_agent)
    }

    async fn send(
        &self,
        url: &Url,
        headers: &[(String, String)],
        pins: &[IpAddr],
        timeout: Option<Duration>,
    ) -> Result<Response, EmbedError> {
        let verify_ssl = self.config.verify_ssl;
        let host = url
            .host_str()
            .unwrap_or_default()
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_owned();
        let port = url.port_or_known_default().unwrap_or(80);
        let addresses: Vec<SocketAddr> = pins.iter().map(|ip| SocketAddr::new(*ip, port)).collect();

        let mut request = self
            .client()
            .get(url.as_str())
            .timeout(timeout.unwrap_or(Duration::ZERO))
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

        for (name, value) in headers {
            if name.eq_ignore_ascii_case("user-agent") {
                request = request.user_agent(value);
            } else {
                request = request.header(name, value);
            }
        }

        let streamed = request
            .stream()
            .await
            .map_err(|error| EmbedError::network(url.as_str(), error.to_string()))?;

        let mut response = Response::new(streamed.status().as_u16(), url.clone());

        for (name, value) in streamed.headers() {
            response.headers.push((
                name.as_str().to_owned(),
                String::from_utf8_lossy(value.as_bytes()).trim().to_owned(),
            ));
        }

        let content_type = response.header_line("content-type").to_lowercase();
        let binary =
            !content_type.is_empty() && !["text", "html", "json"].iter().any(|kind| content_type.contains(kind));

        if !binary {
            let mut chunks = streamed.chunks();

            while let Some(chunk) = chunks.next().await {
                let chunk = chunk.map_err(|error| EmbedError::network(url.as_str(), error.to_string()))?;
                let room = MAX_BODY.saturating_sub(response.body.len());
                response.body.extend_from_slice(&chunk[..chunk.len().min(room)]);

                if response.body.len() >= MAX_BODY {
                    break;
                }
            }
        }

        Ok(response)
    }
}
