use super::with_path;
use crate::support::{clean_path, html};
use crate::{Adapter, EmbedCode, Extractor, detectors};

/// slides.com: the presentation player.
pub struct Slides;

impl Adapter for Slides {
    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        detectors::code(extractor).or_else(|| {
            let uri = extractor.uri();
            let src = with_path(uri, &clean_path(&format!("{}/embed", uri.path())));

            Some(EmbedCode::new(
                html(
                    "iframe",
                    [
                        ("src", (&src).into()),
                        ("width", 576.into()),
                        ("height", 420.into()),
                        ("style", "border:none".into()),
                        ("frameborder", 0.into()),
                        ("allowTransparency", "true".into()),
                    ],
                    None,
                ),
                Some(576),
                Some(420),
            ))
        })
    }
}
