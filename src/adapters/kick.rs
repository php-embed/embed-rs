use std::sync::LazyLock;

use async_trait::async_trait;
use regex::Regex;
use serde_json::Value;
use url::Url;

use super::fetch_json;
use crate::http::Crawler;
use crate::support::html;
use crate::{Adapter, Api, EmbedCode, Extractor, Page, Source, detectors};

const RESERVED_PATHS: [&str; 10] = [
    "browse",
    "categories",
    "category",
    "following",
    "search",
    "dashboard",
    "settings",
    "privacy-policy",
    "terms-of-service",
    "community-guidelines",
];

/// kick.com: the channel player, and the video API for titles and thumbnails.
pub struct Kick;

impl Kick {
    /// The channel and the video uuid of a video path.
    pub fn parse_video_path(path: &str) -> Option<(String, String)> {
        static VIDEO: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)^/([\w-]+)/videos/([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})/?$")
                .unwrap()
        });

        VIDEO
            .captures(path)
            .map(|captures| (captures[1].to_owned(), captures[2].to_lowercase()))
    }

    /// The channel of a channel path.
    pub fn parse_channel_path(path: &str) -> Option<String> {
        static CHANNEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/([\w-]+)/?$").unwrap());

        CHANNEL
            .captures(path)
            .map(|captures| captures[1].to_owned())
            .filter(|channel| !RESERVED_PATHS.contains(&channel.to_lowercase().as_str()))
    }
}

#[async_trait]
impl Adapter for Kick {
    async fn api(&self, page: &Page, crawler: &Crawler) -> Option<Api> {
        let Some((channel, uuid)) = Self::parse_video_path(page.uri.path()) else {
            return Some(Api::empty(page.uri.clone()));
        };

        let endpoint = Url::parse(&format!("https://kick.com/api/v1/video/{uuid}")).ok()?;
        let mut data = fetch_json(crawler, &endpoint, &[]).await;

        // The single video endpoint doesn't always include a thumbnail, but the channel's
        // video list does.
        let channel: String = crate::support::rawurlencode(&channel);
        let list_url = Url::parse(&format!("https://kick.com/api/v2/channels/{channel}/videos")).ok()?;
        let list = fetch_json(crawler, &list_url, &[]).await;

        let items: Vec<Value> = crate::api::values(Some(list));
        let item = items.into_iter().find(|item| {
            item.get("video")
                .and_then(|video| video.get("uuid"))
                .and_then(Value::as_str)
                == Some(uuid.as_str())
        });

        if let (Some(item), Value::Object(map)) = (item, &mut data) {
            map.insert("list_item".to_owned(), item);
        }

        Some(Api::new(data, Some(endpoint), page.uri.clone()))
    }

    fn author_name(&self, extractor: &Extractor) -> Option<String> {
        extractor
            .api()
            .str(["livestream", "channel", "user", "username"])
            .or_else(|| detectors::author_name(extractor))
    }

    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        let channel = Self::parse_channel_path(extractor.uri().path())?;
        let channel: String = crate::support::rawurlencode(&channel);

        // Kick has no documented player for videos and clips, and their og:video is an HLS
        // playlist that can't be an iframe.
        Some(EmbedCode::new(
            html(
                "iframe",
                [
                    ("src", format!("https://player.kick.com/{channel}").into()),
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

    fn image(&self, extractor: &Extractor) -> Option<Url> {
        let api = extractor.api();

        api.url(["list_item", "thumbnail", "src"])
            .or_else(|| api.url(["livestream", "thumbnail"]))
            .or_else(|| detectors::image(extractor))
    }

    fn title(&self, extractor: &Extractor) -> Option<String> {
        let api = extractor.api();

        api.str(["livestream", "session_title"])
            .or_else(|| api.str(["list_item", "session_title"]))
            .or_else(|| detectors::title(extractor))
    }
}
