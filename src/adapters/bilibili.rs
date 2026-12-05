use std::sync::LazyLock;

use regex::Regex;
use url::Url;

use crate::support::{html, http_build_query};
use crate::{Adapter, EmbedCode, Extractor, detectors};

const ERROR_TITLES: [&str; 2] = ["出错啦", "视频去哪了呢"];

/// bilibili.com: the official player, and no data from error pages.
pub struct Bilibili;

impl Bilibili {
    /// Whether the page is Bilibili's error page.
    pub fn is_error_page(extractor: &Extractor) -> bool {
        extractor
            .document()
            .title()
            .is_some_and(|title| ERROR_TITLES.iter().any(|error| title.contains(error)))
    }

    /// Whether a text is an unrendered template.
    pub fn is_template(text: &str) -> bool {
        static TEMPLATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{\$\d+\}|\bundefined\b").unwrap());
        TEMPLATE.is_match(text)
    }

    /// The `bvid` or `aid` of a video path.
    pub fn parse_video_path(path: &str) -> Option<(&'static str, String)> {
        static BVID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/video/(BV[0-9A-Za-z]{10})(?:/|$)").unwrap());
        static AID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^/video/av(\d+)(?:/|$)").unwrap());

        if let Some(captures) = BVID.captures(path) {
            return Some(("bvid", captures[1].to_owned()));
        }

        AID.captures(path).map(|captures| ("aid", captures[1].to_owned()))
    }
}

impl Adapter for Bilibili {
    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        let Some((key, id)) = Self::parse_video_path(extractor.uri().path()) else {
            return detectors::code(extractor);
        };

        let query = http_build_query([(key, id.as_str()), ("autoplay", "0")]);
        let code = html(
            "iframe",
            [
                ("src", format!("https://player.bilibili.com/player.html?{query}").into()),
                ("frameborder", 0.into()),
                ("allowfullscreen", "true".into()),
                ("scrolling", "no".into()),
                ("width", 640.into()),
                ("height", 360.into()),
            ],
            None,
        );

        Some(EmbedCode::new(code, Some(640), Some(360)))
    }

    fn title(&self, extractor: &Extractor) -> Option<String> {
        if Self::is_error_page(extractor) {
            return None;
        }
        detectors::title(extractor)
    }

    fn description(&self, extractor: &Extractor) -> Option<String> {
        if Self::is_error_page(extractor) {
            return None;
        }
        detectors::description(extractor).filter(|description| !Self::is_template(description))
    }

    fn image(&self, extractor: &Extractor) -> Option<Url> {
        if Self::is_error_page(extractor) {
            return None;
        }
        detectors::image(extractor)
    }
}
