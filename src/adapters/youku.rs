use std::sync::LazyLock;

use regex::Regex;

use crate::support::html;
use crate::{Adapter, EmbedCode, Extractor, detectors};

/// youku.com and tudou.com: Youku's player.
pub struct Youku;

impl Youku {
    /// The video id of a `/v_show/id_{id}.html` path.
    pub fn parse_video_path(path: &str) -> Option<String> {
        static VIDEO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/v_show/id_([0-9A-Za-z=]+)\.html$").unwrap());
        VIDEO.captures(path).map(|captures| captures[1].to_owned())
    }
}

impl Adapter for Youku {
    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        let Some(id) = Self::parse_video_path(extractor.uri().path()) else {
            return detectors::code(extractor);
        };

        let id = crate::support::rawurlencode(&id);

        Some(EmbedCode::new(
            html(
                "iframe",
                [
                    ("src", format!("https://player.youku.com/embed/{id}").into()),
                    ("frameborder", 0.into()),
                    ("allowfullscreen", "true".into()),
                    ("scrolling", "no".into()),
                    ("width", 640.into()),
                    ("height", 360.into()),
                ],
                None,
            ),
            Some(640),
            Some(360),
        ))
    }
}
