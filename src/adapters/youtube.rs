use std::sync::LazyLock;

use regex::Regex;
use url::Url;

use crate::support::{get_directory, match_path, query_value};
use crate::{Adapter, EmbedCode, Extractor, Source, detectors};

/// youtube.com: start and end times in the player, full size thumbnails, and channel feeds.
pub struct Youtube;

impl Youtube {
    /// Seconds from `90`, `1m30s`, or `1h2m3s`. Zero and malformed times give `None`.
    pub fn parse_time(time: &str) -> Option<i64> {
        static DIGITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+$").unwrap());
        static UNITS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:(\d+)h)?(?:(\d+)m)?(?:(\d+)s)?$").unwrap());

        let seconds = if DIGITS.is_match(time) {
            time.parse::<i64>().ok()?
        } else if !time.is_empty()
            && let Some(captures) = UNITS.captures(time)
        {
            let unit = |index| {
                captures
                    .get(index)
                    .map_or(0, |unit: regex::Match<'_>| unit.as_str().parse::<i64>().unwrap_or(0))
            };
            unit(1) * 3600 + unit(2) * 60 + unit(3)
        } else {
            return None;
        };

        (seconds > 0).then_some(seconds)
    }

    fn detect_time(extractor: &Extractor, names: &[&str]) -> Option<i64> {
        [extractor.request_uri(), extractor.uri()].into_iter().find_map(|uri| {
            names
                .iter()
                .find_map(|name| query_value(uri, name).and_then(|value| Self::parse_time(&value)))
        })
    }

    fn with_times(code: EmbedCode, times: &[(&str, i64)]) -> EmbedCode {
        static IFRAME: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"(?i)(<iframe\b[^>]*?\bsrc=")(https://www\.youtube(?:-nocookie)?\.com/embed/[^"]*)(")"#)
                .unwrap()
        });

        let html = IFRAME.replacen(&code.html, 1, |captures: &regex::Captures<'_>| {
            let mut src = captures[2].to_owned();

            for (name, value) in times {
                let present = Regex::new(&format!(r"[?&](?:amp;)?{name}=")).is_ok_and(|regex| regex.is_match(&src));
                if !present {
                    src.push(if src.contains('?') { '&' } else { '?' });
                    src.push_str(&format!("{name}={value}"));
                }
            }

            format!("{}{src}{}", &captures[1], &captures[3])
        });

        if html == code.html {
            return code;
        }

        EmbedCode::new(html.into_owned(), code.width, code.height)
    }
}

impl Adapter for Youtube {
    fn feeds(&self, extractor: &Extractor) -> Vec<Url> {
        let feeds = detectors::feeds(extractor);

        if !feeds.is_empty() {
            return feeds;
        }

        let uri = extractor.uri();
        if !match_path("/channel/*", uri.path()) {
            return Vec::new();
        }

        let id = get_directory(uri.path(), 1).unwrap_or_default();

        Url::parse(&format!("https://www.youtube.com/feeds/videos.xml?channel_id={id}"))
            .into_iter()
            .collect()
    }

    fn image(&self, extractor: &Extractor) -> Option<Url> {
        static HQ: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/vi/([^/]+)/hqdefault\.jpg$").unwrap());

        let image = detectors::image(extractor)?;

        if image.host_str() != Some("i.ytimg.com") {
            return Some(image);
        }

        let Some(captures) = HQ.captures(image.path()) else {
            return Some(image);
        };

        let maxres = format!("/vi/{}/maxresdefault.jpg", &captures[1]);

        ["og:image", "twitter:image"]
            .iter()
            .filter_map(|key| extractor.metas().url(*key))
            .find(|url| url.host_str() == Some("i.ytimg.com") && url.path() == maxres)
            .or(Some(image))
    }

    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        let code = detectors::code(extractor)?;

        let times: Vec<(&str, i64)> = [
            ("start", Self::detect_time(extractor, &["start", "t"])),
            ("end", Self::detect_time(extractor, &["end"])),
        ]
        .into_iter()
        .filter_map(|(name, time)| Some((name, time?)))
        .collect();

        if times.is_empty() {
            return Some(code);
        }

        Some(Self::with_times(code, &times))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_parse() {
        assert_eq!(Youtube::parse_time("90"), Some(90));
        assert_eq!(Youtube::parse_time("1m30s"), Some(90));
        assert_eq!(Youtube::parse_time("1h2m3s"), Some(3723));
        assert_eq!(Youtube::parse_time("0"), None);
        assert_eq!(Youtube::parse_time("abc"), None);
    }

    #[test]
    fn times_reach_the_iframe() {
        let code = EmbedCode::new(
            r#"<iframe width="200" src="https://www.youtube.com/embed/abc?feature=oembed"></iframe>"#,
            Some(200),
            Some(113),
        );
        let code = Youtube::with_times(code, &[("start", 90)]);

        assert_eq!(
            code.html,
            r#"<iframe width="200" src="https://www.youtube.com/embed/abc?feature=oembed&start=90"></iframe>"#
        );
    }
}
