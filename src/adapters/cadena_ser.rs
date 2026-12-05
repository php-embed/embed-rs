use super::with_path;
use crate::support::{clean_path, html, match_path};
use crate::{Adapter, EmbedCode, Extractor, detectors};

/// play.cadenaser.com: the audio widget.
pub struct CadenaSer;

impl Adapter for CadenaSer {
    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        detectors::code(extractor).or_else(|| {
            let uri = extractor.uri();

            if !match_path("/audio/*", uri.path()) {
                return None;
            }

            let src = with_path(uri, &clean_path(&format!("/widget/{}", uri.path())));
            let code = html(
                "iframe",
                [
                    ("src", (&src).into()),
                    ("frameborder", 0.into()),
                    ("width", "100%".into()),
                    ("height", "360".into()),
                    ("allowTransparency", "true".into()),
                ],
                None,
            );

            Some(EmbedCode::new(code, None, Some(360)))
        })
    }
}
