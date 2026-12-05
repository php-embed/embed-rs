use crate::support::html;
use crate::{Adapter, EmbedCode, Extractor, detectors};

/// ideone.com: the code widget.
pub struct Ideone;

impl Adapter for Ideone {
    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        detectors::code(extractor).or_else(|| {
            let id = extractor.uri().path().split('/').nth(1).unwrap_or_default();

            if id.is_empty() || id == "0" {
                return None;
            }

            Some(EmbedCode::new(
                html(
                    "script",
                    [("src", format!("https://ideone.com/e.js/{id}").into())],
                    None,
                ),
                None,
                None,
            ))
        })
    }
}
