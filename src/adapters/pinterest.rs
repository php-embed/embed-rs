use crate::support::html;
use crate::{Adapter, EmbedCode, Extractor, detectors};

/// pinterest.com: the pin widget.
pub struct Pinterest;

impl Adapter for Pinterest {
    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        detectors::code(extractor).or_else(|| {
            let uri = extractor.uri();

            if !crate::support::match_path("/pin/*", uri.path()) {
                return None;
            }

            let code = html("a", [("data-pin-do", "embedPin".into()), ("href", uri.into())], None)
                + &html(
                    "script",
                    [
                        ("async", true.into()),
                        ("defer", true.into()),
                        ("src", "//assets.pinterest.com/js/pinit.js".into()),
                    ],
                    None,
                );

            Some(EmbedCode::new(code, Some(236), Some(442)))
        })
    }
}
