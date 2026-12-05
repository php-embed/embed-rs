//! A response read by the [`Crawler`](super::Crawler).

use url::Url;

/// A page, oEmbed, or API response, after every redirect.
///
/// Like the PHP version, a status outside `2xx` is still a response: a `404` page has a title
/// too. Binary bodies (anything that isn't text, HTML, or JSON) aren't downloaded, and text
/// bodies stop at 5 MB.
#[derive(Debug, Clone)]
pub struct Response {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Vec<u8>,
    pub(crate) url: Url,
}

impl Response {
    /// A response built by hand, as adapters and tests do.
    pub fn new(status: u16, url: Url) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Vec::new(),
            url,
        }
    }

    /// Add a header.
    #[must_use]
    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.to_lowercase(), value.into()));
        self
    }

    /// Set the body.
    #[must_use]
    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    /// The status code.
    pub fn status(&self) -> u16 {
        self.status
    }

    /// Whether the status is `2xx`.
    pub fn successful(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The values of a header, joined with `, `, like PSR-7's `getHeaderLine()`.
    pub fn header_line(&self, name: &str) -> String {
        let name = name.to_lowercase();

        self.headers
            .iter()
            .filter(|(header, _)| *header == name)
            .map(|(_, value)| value.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Every header, with lowercase names, in the order they arrived.
    pub fn headers(&self) -> &[(String, String)] {
        &self.headers
    }

    /// The body as bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.body
    }

    /// The body as text, replacing invalid UTF-8.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// The body as JSON, or `None` when it isn't.
    pub fn json(&self) -> Option<serde_json::Value> {
        serde_json::from_slice(&self.body).ok()
    }

    /// The URL that answered, after every redirect, like PHP's `Content-Location`.
    pub fn url(&self) -> &Url {
        &self.url
    }

    /// The `Content-Type`, without parameters, in lowercase.
    pub fn content_type(&self) -> Option<String> {
        let line = self.header_line("content-type");
        let mime = line.split(';').next().unwrap_or_default().trim().to_lowercase();

        (!mime.is_empty()).then_some(mime)
    }
}

impl Response {
    /// Whether the body is text, HTML, or JSON, the only bodies Embed reads.
    pub(crate) fn is_text(&self) -> bool {
        let content_type = self.header_line("content-type").to_lowercase();

        content_type.is_empty() || ["text", "html", "json"].iter().any(|kind| content_type.contains(kind))
    }

    /// Add a chunk of the body, up to the limit. Returns whether there is room for more.
    pub(crate) fn push_body(&mut self, chunk: &[u8]) -> bool {
        let room = super::transport::MAX_BODY.saturating_sub(self.body.len());
        self.body.extend_from_slice(&chunk[..chunk.len().min(room)]);

        self.body.len() < super::transport::MAX_BODY
    }

    /// Apply the rules of a read body to a response built whole, as fakes build them.
    pub(crate) fn limited(mut self) -> Self {
        if !self.is_text() {
            self.body.clear();
        }
        self.body.truncate(super::transport::MAX_BODY);
        self
    }
}
