use super::with_path;
use crate::support::{clean_path, html, match_path};
use crate::{Adapter, EmbedCode, Extractor, detectors};

/// flickr.com: the photo player.
pub struct Flickr;

impl Adapter for Flickr {
    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        detectors::code(extractor).or_else(|| {
            let uri = extractor.uri();

            if !match_path("/photos/*", uri.path()) {
                return None;
            }

            let src = with_path(uri, &clean_path(&format!("{}/player", uri.path())));
            let code = html(
                "iframe",
                [
                    ("src", (&src).into()),
                    ("width", 640.into()),
                    ("height", 425.into()),
                    ("style", "border:none".into()),
                    ("frameborder", 0.into()),
                    ("allowTransparency", "true".into()),
                ],
                None,
            );

            Some(EmbedCode::new(code, Some(640), Some(425)))
        })
    }
}
