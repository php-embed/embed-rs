use std::sync::LazyLock;

use regex::Regex;
use url::Url;

use crate::support::{html, query_value};
use crate::{Adapter, EmbedCode, Extractor, detectors};

/// drive.google.com: the preview player of shared files.
pub struct GoogleDrive;

impl GoogleDrive {
    /// The id of a file URL, from `/file/d/{id}` or `/open?id={id}`.
    pub fn parse_file_id(url: &Url) -> Option<String> {
        static FILE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^/file(?:/u/\d+)?/d/([A-Za-z0-9_-]{10,})(?:/|$)").unwrap());
        static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{10,}$").unwrap());

        if let Some(captures) = FILE.captures(url.path()) {
            return Some(captures[1].to_owned());
        }

        if url.path() != "/open" {
            return None;
        }

        query_value(url, "id").filter(|id| ID.is_match(id))
    }
}

impl Adapter for GoogleDrive {
    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        if let Some(code) = detectors::code(extractor) {
            return Some(code);
        }

        // Private or deleted files answer with an error status, there is nothing to embed.
        if extractor.response().status() >= 400 {
            return None;
        }

        let id = Self::parse_file_id(extractor.uri()).or_else(|| Self::parse_file_id(extractor.request_uri()))?;
        let id: String = crate::support::rawurlencode(&id);

        Some(EmbedCode::new(
            html(
                "iframe",
                [
                    ("src", format!("https://drive.google.com/file/d/{id}/preview").into()),
                    ("width", 640.into()),
                    ("height", 480.into()),
                    ("allow", "autoplay".into()),
                    ("frameborder", 0.into()),
                    ("allowfullscreen", "true".into()),
                ],
                None,
            ),
            Some(640),
            Some(480),
        ))
    }
}
