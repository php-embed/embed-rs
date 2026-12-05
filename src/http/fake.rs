//! Fake responses for tests, without network.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use regex::Regex;

use super::Response;
use super::transport::{Request, Transport};
use crate::errors::EmbedError;

/// A transport that answers every request with a fake response and records it, like
/// `client::fake()` in [Laravel Rust](https://laravel.com/rust/docs/http-client#testing).
///
/// Patterns match anywhere in the URL and support `*` wildcards, matching in registration
/// order. Requests that match no pattern get an empty `200` response.
///
/// ```
/// use embed_kit::http::{Fake, Request, response};
/// use embed_kit::{Embed, UrlPolicy};
///
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() -> Result<(), embed_kit::EmbedError> {
/// let http = Fake::new()
///     .with("*/missing", 404)
///     .with("*", |request: &Request| {
///         response()
///             .header("content-type", "text/html")
///             .body(format!("<title>{}</title>", request.uri().path()))
///     });
///
/// let info = Embed::new()
///     .url_policy(UrlPolicy::default().with_resolver(|_| vec!["93.184.215.14".to_owned()]))
///     .transport(http.clone())
///     .get("https://example.com/hola")
///     .await?;
///
/// assert_eq!(info.title(), Some("/hola"));
/// http.assert_sent(|request| request.url() == "https://example.com/hola");
/// # Ok(()) }
/// ```
#[derive(Clone, Default)]
pub struct Fake {
    handlers: Arc<Mutex<Vec<(Regex, FakeHandler)>>>,
    sent: Arc<Mutex<Vec<Request>>>,
}

impl Fake {
    /// A fake that answers every request with an empty `200` response.
    pub fn new() -> Self {
        Self::default()
    }

    /// Answer the URLs that match a pattern.
    #[must_use]
    pub fn with(self, pattern: &str, handler: impl Into<FakeHandler>) -> Self {
        let pattern = pattern.split('*').map(regex::escape).collect::<Vec<_>>().join(".*");
        let pattern = Regex::new(&pattern).expect("an escaped pattern is a valid regex");

        self.handlers.lock().unwrap().push((pattern, handler.into()));
        self
    }

    /// Every request the fake received, in order.
    pub fn sent(&self) -> Vec<Request> {
        self.sent.lock().unwrap().clone()
    }

    /// Assert that a request matches.
    #[track_caller]
    pub fn assert_sent(&self, predicate: impl Fn(&Request) -> bool) -> &Self {
        assert!(
            self.sent().iter().any(predicate),
            "no request matched; sent: {}",
            self.urls()
        );
        self
    }

    /// Assert that no request matches.
    #[track_caller]
    pub fn assert_not_sent(&self, predicate: impl Fn(&Request) -> bool) -> &Self {
        assert!(
            !self.sent().iter().any(predicate),
            "a request matched; sent: {}",
            self.urls()
        );
        self
    }

    /// Assert how many requests were sent.
    #[track_caller]
    pub fn assert_sent_count(&self, expected: usize) -> &Self {
        let sent = self.sent().len();
        assert_eq!(
            sent,
            expected,
            "expected {expected} requests, sent {sent}: {}",
            self.urls()
        );
        self
    }

    /// Assert that no request was sent.
    #[track_caller]
    pub fn assert_nothing_sent(&self) -> &Self {
        assert!(
            self.sent().is_empty(),
            "expected no requests to be sent; sent: {}",
            self.urls()
        );
        self
    }

    fn urls(&self) -> String {
        self.sent()
            .iter()
            .map(|request| format!("GET {}", request.url()))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[async_trait]
impl Transport for Fake {
    async fn send(&self, request: &Request) -> Result<Response, EmbedError> {
        self.sent.lock().unwrap().push(request.clone());

        let fake = {
            let handlers = self.handlers.lock().unwrap();
            handlers
                .iter()
                .find(|(pattern, _)| pattern.is_match(request.url()))
                .map(|(_, handler)| handler.respond(request))
        };

        let fake = fake.unwrap_or_default();
        let mut response = Response::new(fake.status, request.uri().clone()).body(fake.body);
        for (name, value) in fake.headers {
            response = response.header(&name, value);
        }

        Ok(response.limited())
    }
}

/// A fake response: `200` and empty unless you change it.
///
/// ```
/// let response = embed_kit::http::response().status(404).header("content-type", "text/html").body("Not here");
/// ```
#[derive(Debug, Clone)]
pub struct FakeResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Default for FakeResponse {
    fn default() -> Self {
        Self {
            status: 200,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }
}

/// A fake response to build, like `client::response()`.
pub fn response() -> FakeResponse {
    FakeResponse::default()
}

impl FakeResponse {
    /// The status code.
    #[must_use]
    pub fn status(mut self, status: u16) -> Self {
        self.status = status;
        self
    }

    /// Add a header. Adding the same name again sends both values.
    #[must_use]
    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.to_owned(), value.into()));
        self
    }

    /// The body.
    #[must_use]
    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }
}

impl From<u16> for FakeResponse {
    fn from(status: u16) -> Self {
        response().status(status)
    }
}

/// What answers the requests of a pattern: a response, a status, or a closure.
#[derive(Clone)]
pub struct FakeHandler(Arc<dyn Fn(&Request) -> FakeResponse + Send + Sync>);

impl FakeHandler {
    fn respond(&self, request: &Request) -> FakeResponse {
        (self.0)(request)
    }
}

impl From<FakeResponse> for FakeHandler {
    fn from(response: FakeResponse) -> Self {
        Self(Arc::new(move |_| response.clone()))
    }
}

impl From<u16> for FakeHandler {
    fn from(status: u16) -> Self {
        response().status(status).into()
    }
}

impl<F, R> From<F> for FakeHandler
where
    F: Fn(&Request) -> R + Send + Sync + 'static,
    R: Into<FakeResponse>,
{
    fn from(handler: F) -> Self {
        Self(Arc::new(move |request| handler(request).into()))
    }
}
