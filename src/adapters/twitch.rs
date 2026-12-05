use std::sync::LazyLock;

use regex::Regex;

use crate::support::{html, http_build_query};
use crate::{Adapter, EmbedCode, Extractor, detectors};

/// twitch.tv: the players of videos, clips, and channels, with the `twitch:parent` setting.
pub struct Twitch;

impl Twitch {
    fn video_id(path: &str) -> Option<String> {
        static VIDEO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/videos/(\d+)$").unwrap());
        VIDEO.captures(path).map(|captures| captures[1].to_owned())
    }

    fn clip_id(host: &str, path: &str) -> Option<String> {
        static CLIP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/[A-Za-z0-9_]+/clip/([A-Za-z0-9_-]+)$").unwrap());
        static SHORT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/([A-Za-z0-9_-]+)$").unwrap());

        if let Some(captures) = CLIP.captures(path) {
            return Some(captures[1].to_owned());
        }

        if host == "clips.twitch.tv"
            && let Some(captures) = SHORT.captures(path)
            && &captures[1] != "embed"
        {
            return Some(captures[1].to_owned());
        }

        None
    }

    fn channel_id(path: &str) -> Option<String> {
        static CHANNEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/([A-Za-z0-9_]+)$").unwrap());
        CHANNEL.captures(path).map(|captures| captures[1].to_owned())
    }

    fn iframe(params: &[(&str, &str)]) -> String {
        let mut query = vec![("autoplay", "false")];
        query.extend_from_slice(params);

        Self::player(format!("https://player.twitch.tv/?{}", http_build_query(query)))
    }

    fn player(src: String) -> String {
        html(
            "iframe",
            [
                ("src", src.into()),
                ("frameborder", 0.into()),
                ("allowfullscreen", "true".into()),
                ("scrolling", "no".into()),
                ("height", 378.into()),
                ("width", 620.into()),
            ],
            None,
        )
    }

    fn script(key: &str, value: &str) -> String {
        format!(
            "<div id=\"twitch-embed\"></div>\n<script src=\"https://player.twitch.tv/js/embed/v1.js\"></script>\n<script type=\"text/javascript\">\n    new Twitch.Player(\"twitch-embed\", {{ {key}: \"{value}\" }});\n</script>"
        )
    }
}

impl Adapter for Twitch {
    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        if let Some(code) = detectors::code(extractor) {
            return Some(code);
        }

        let path = extractor.uri().path();
        let parent = extractor
            .setting("twitch:parent")
            .and_then(|parent| crate::api::scalar_text(parent.clone()));

        if let Some(id) = Self::video_id(path) {
            let code = match &parent {
                Some(parent) => Self::iframe(&[("video", &format!("v{id}")), ("parent", parent)]),
                None => Self::script("video", &id),
            };
            return Some(EmbedCode::new(code, Some(620), Some(378)));
        }

        if let Some(id) = Self::clip_id(extractor.uri().host_str().unwrap_or_default(), path) {
            // Clips only have an iframe player, and it needs a parent.
            let parent = parent?;
            let query = http_build_query([("clip", id.as_str()), ("parent", &parent), ("autoplay", "false")]);
            return Some(EmbedCode::new(
                Self::player(format!("https://clips.twitch.tv/embed?{query}")),
                Some(620),
                Some(378),
            ));
        }

        let id = Self::channel_id(path)?;
        let code = match &parent {
            Some(parent) => Self::iframe(&[("channel", &id), ("parent", parent)]),
            None => Self::script("channel", &id),
        };

        Some(EmbedCode::new(code, Some(620), Some(378)))
    }
}
