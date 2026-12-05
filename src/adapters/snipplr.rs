use crate::support::{html, match_path};
use crate::{Adapter, EmbedCode, Extractor, detectors};

/// snipplr.com: the snippet widget.
pub struct Snipplr;

impl Adapter for Snipplr {
    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        detectors::code(extractor).or_else(|| {
            let path = extractor.uri().path();

            if !match_path("/view/*", path) {
                return None;
            }

            let id = path.split('/').nth(2).unwrap_or_default();
            let link =
                format!(r#"<a target="blank" href="https://snipplr.com/view/{id}">View this snippet</a> on Snipplr"#);

            let code = html(
                "div",
                [
                    ("id", format!("snipplr_embed_{id}").into()),
                    ("class", "snipplr_embed".into()),
                ],
                Some(&link),
            ) + &html(
                "script",
                [
                    ("type", "text/javascript".into()),
                    ("src", "https://snipplr.com/js/embed.js".into()),
                ],
                None,
            ) + &html(
                "script",
                [
                    ("type", "text/javascript".into()),
                    ("src", format!("https://snipplr.com/json/{id}").into()),
                ],
                None,
            );

            Some(EmbedCode::new(code, None, None))
        })
    }
}
