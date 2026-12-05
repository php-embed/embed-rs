use std::sync::LazyLock;

use regex::Regex;
use url::Url;

use crate::support::{html, query_value};
use crate::{Adapter, EmbedCode, Extractor, detectors};

/// v.qq.com: Tencent Video's share player.
pub struct TencentVideo;

impl TencentVideo {
    /// The video id of a cover or page URL.
    pub fn parse_video_id(url: &Url) -> Option<String> {
        static PAGE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)^/x/(?:cover/[0-9a-z]+|page)/([0-9a-z]{11})\.html$").unwrap());
        static COVER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^/x/cover/[0-9a-z]+\.html$").unwrap());
        static VID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[0-9a-z]{11}$").unwrap());

        if let Some(captures) = PAGE.captures(url.path()) {
            return Some(captures[1].to_owned());
        }

        if !COVER.is_match(url.path()) {
            return None;
        }

        query_value(url, "vid").filter(|vid| VID.is_match(vid))
    }
}

impl Adapter for TencentVideo {
    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        let Some(vid) = Self::parse_video_id(extractor.uri()) else {
            return detectors::code(extractor);
        };

        let vid: String = crate::support::rawurlencode(&vid);

        Some(EmbedCode::new(
            html(
                "iframe",
                [
                    (
                        "src",
                        format!("https://v.qq.com/txp/iframe/player.html?vid={vid}").into(),
                    ),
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
