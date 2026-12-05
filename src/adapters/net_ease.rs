use std::sync::LazyLock;

use regex::Regex;
use url::Url;

use crate::support::{html, http_build_query, query_value};
use crate::{Adapter, EmbedCode, Extractor, Source, detectors};

/// music.163.com: the outchain player, and routes written in the fragment.
pub struct NetEase;

impl NetEase {
    /// The player type and the id of a song, album, or playlist URL.
    pub fn parse_uri(url: &Url) -> Option<(u8, String)> {
        static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+$").unwrap());

        let kind = match url.path().trim_matches('/') {
            "song" => 2,
            "album" => 1,
            "playlist" => 0,
            _ => return None,
        };

        let id = query_value(url, "id").filter(|id| ID.is_match(id))?;

        Some((kind, id))
    }
}

impl Adapter for NetEase {
    fn normalize_url(&self, mut url: Url) -> Url {
        static ROUTE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^/(?:m/)?(song|album|playlist|mv)\?(.*)$").unwrap());

        let Some(captures) = url.fragment().and_then(|fragment| ROUTE.captures(fragment)) else {
            return url;
        };

        let path = format!("/{}", &captures[1]);
        let query = captures[2].to_owned();

        url.set_path(&path);
        url.set_query(Some(&query));
        url.set_fragment(None);
        url
    }

    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        let Some((kind, id)) = Self::parse_uri(extractor.uri()) else {
            return detectors::code(extractor);
        };

        let query = http_build_query([
            ("type", kind.to_string()),
            ("id", id),
            ("auto", "0".to_owned()),
            ("height", "66".to_owned()),
        ]);

        Some(EmbedCode::new(
            html(
                "iframe",
                [
                    ("src", format!("https://music.163.com/outchain/player?{query}").into()),
                    ("frameborder", 0.into()),
                    ("scrolling", "no".into()),
                    ("width", 330.into()),
                    ("height", 86.into()),
                ],
                None,
            ),
            Some(330),
            Some(86),
        ))
    }

    fn author_name(&self, extractor: &Extractor) -> Option<String> {
        static SINGER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"由\s*(.+?)\s*演唱").unwrap());

        detectors::author_name(extractor).or_else(|| {
            let description = extractor.metas().str(["description", "og:description"])?;
            SINGER.captures(&description).map(|captures| captures[1].to_owned())
        })
    }
}
