//! The generic detection of every property, like the `Embed\Detectors` classes.
//!
//! Adapters call these functions to fall back to the generic value, as PHP adapters call
//! `parent::detect()`. Each function reads its sources in the same order as the PHP version.

use std::sync::LazyLock;

use indexmap::IndexMap;
use laravel::time::ZonedDateTime;
use laravel::time::civil::Date;
use laravel::time::tz::TimeZone;
use regex::Regex;
use url::Url;

use crate::support::{self, html};
use crate::{EmbedCode, Extractor, Source};

const FEED_TYPES: [&str; 6] = [
    "application/atom+xml",
    "application/json",
    "application/rdf+xml",
    "application/rss+xml",
    "application/xml",
    "text/xml",
];

const HLS_TYPES: [&str; 2] = ["application/x-mpegurl", "application/vnd.apple.mpegurl"];

static SUFFIXES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    include_str!("../resources/suffix.txt")
        .lines()
        .filter(|line| !line.is_empty())
        .collect()
});

fn filled(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.trim().is_empty())
}

/// The author's name: oEmbed `author_name`, then the author metas.
pub fn author_name(extractor: &Extractor) -> Option<String> {
    filled(extractor.oembed().str("author_name")).or_else(|| {
        extractor.metas().str([
            "article:author",
            "book:author",
            "sailthru.author",
            "lp.article:author",
            "twitter:creator",
            "dcterms.creator",
            "author",
        ])
    })
}

/// The author's URL: oEmbed `author_url`, then the Twitter profile of `twitter:creator`.
pub fn author_url(extractor: &Extractor) -> Option<Url> {
    extractor.oembed().url("author_url").or_else(|| {
        let user = extractor.metas().str("twitter:creator")?;
        Url::parse(&format!("https://twitter.com/{}", user.trim_start_matches('@'))).ok()
    })
}

/// The CMS, from the host or the `generator` meta.
pub fn cms(extractor: &Extractor) -> Option<String> {
    let host = extractor.uri().host_str().unwrap_or_default();

    if host.contains(".blogspot.com") {
        return Some("blogspot".to_owned());
    }

    if host.contains(".wordpress.com") {
        return Some("wordpress".to_owned());
    }

    extractor
        .document()
        .select_with("meta", &[("name", "generator")])
        .str_all(Some("content"))
        .into_iter()
        .find_map(|generator| {
            let generator = generator.to_lowercase();

            if generator == "blogger" {
                Some("blogspot")
            } else if generator.starts_with("mediawiki") {
                Some("mediawiki")
            } else if generator.starts_with("wordpress") {
                Some("wordpress")
            } else if generator.starts_with("opennemas") {
                Some("opennemas")
            } else {
                None
            }
        })
        .map(str::to_owned)
}

/// The code: oEmbed `html` (or its photo), then `og:video`, then `twitter:player`, then the
/// page itself when it's a video, an audio, or an image.
pub fn code(extractor: &Extractor) -> Option<EmbedCode> {
    code_from_embed(extractor)
        .or_else(|| code_from_open_graph(extractor))
        .or_else(|| code_from_twitter(extractor))
        .or_else(|| code_from_content_type(extractor))
}

fn code_from_embed(extractor: &Extractor) -> Option<EmbedCode> {
    let oembed = extractor.oembed();

    let Some(html) = oembed.html("html") else {
        return code_from_oembed_photo(extractor);
    };

    if extractor.settings().is_true("mastodon:iframe")
        && let Some(iframe) = mastodon_iframe(extractor, &html, oembed.int("width"))
    {
        return Some(iframe);
    }

    Some(EmbedCode::new(html, oembed.int("width"), oembed.int("height")))
}

fn mastodon_iframe(extractor: &Extractor, code: &str, width: Option<i64>) -> Option<EmbedCode> {
    static TAG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)<blockquote\b[^>]*\bclass="[^"]*\bmastodon-embed\b[^"]*"[^>]*>"#).unwrap());
    static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)\bdata-embed-url="([^"]+)""#).unwrap());

    let tag = TAG.find(code)?.as_str();
    let src = html_escape::decode_html_entities(URL.captures(tag)?.get(1)?.as_str()).into_owned();
    let url = Url::parse(&src).ok()?;

    let same_host = url
        .host_str()
        .is_some_and(|host| host.eq_ignore_ascii_case(extractor.uri().host_str().unwrap_or_default()));

    if url.scheme() != "https" || !same_host || !url.path().ends_with("/embed") {
        return None;
    }

    let width = width.filter(|width| *width > 0).unwrap_or(400);

    let code = html(
        "iframe",
        [
            ("src", src.into()),
            ("class", "mastodon-embed".into()),
            ("style", "max-width: 100%; border: 0".into()),
            ("width", width.into()),
            (
                "sandbox",
                "allow-scripts allow-same-origin allow-popups allow-popups-to-escape-sandbox".into(),
            ),
            ("allowfullscreen", "allowfullscreen".into()),
            ("loading", "lazy".into()),
        ],
        None,
    );

    Some(EmbedCode::new(code, Some(width), None))
}

fn code_from_oembed_photo(extractor: &Extractor) -> Option<EmbedCode> {
    let oembed = extractor.oembed();

    if oembed.str("type").as_deref() != Some("photo") {
        return None;
    }

    let url = oembed.url("url")?;
    let width = oembed.int("width");
    let height = oembed.int("height");

    let code = html(
        "img",
        [
            ("src", (&url).into()),
            ("alt", oembed.str("title").into()),
            ("width", width.into()),
            ("height", height.into()),
        ],
        None,
    );

    Some(EmbedCode::new(code, width, height))
}

fn code_from_open_graph(extractor: &Extractor) -> Option<EmbedCode> {
    let metas = extractor.metas();
    let url = metas.url(["og:video:secure_url", "og:video:url", "og:video"])?;

    let extension = extension(url.path());
    // Like the PHP version, the fallback reads `og:video_type`, with an underscore.
    let kind = if extension.is_empty() {
        metas.str("og:video_type")
    } else {
        Some(extension)
    };
    let declared = metas.str("og:video:type").unwrap_or_default().to_lowercase();
    let kind = kind.map(|kind| kind.to_lowercase());

    if kind.as_deref() == Some("m3u8") || HLS_TYPES.contains(&declared.as_str()) {
        return None;
    }

    let width = metas.int("twitter:player:width");
    let height = metas.int("twitter:player:height");

    let code = match kind.as_deref() {
        Some("swf" | "application/x-shockwave-flash") => return None,
        Some("application/x-mpegurl" | "application/vnd.apple.mpegurl") => return None,
        Some(
            "mp4" | "ogg" | "ogv" | "webm" | "application/mp4" | "video/mp4" | "video/ogg" | "video/ogv" | "video/webm",
        ) => html(
            "video",
            [
                ("src", (&url).into()),
                ("width", width.into()),
                ("height", height.into()),
            ],
            None,
        ),
        _ => iframe(&url, width, height),
    };

    Some(EmbedCode::new(code, width, height))
}

fn code_from_twitter(extractor: &Extractor) -> Option<EmbedCode> {
    let metas = extractor.metas();
    let url = metas.url("twitter:player")?;
    let width = metas.int("twitter:player:width");
    let height = metas.int("twitter:player:height");

    Some(EmbedCode::new(iframe(&url, width, height), width, height))
}

fn iframe(url: &Url, width: Option<i64>, height: Option<i64>) -> String {
    html(
        "iframe",
        [
            ("src", url.into()),
            ("frameborder", 0.into()),
            ("width", width.into()),
            ("height", height.into()),
            ("allowTransparency", "true".into()),
        ],
        None,
    )
}

fn code_from_content_type(extractor: &Extractor) -> Option<EmbedCode> {
    let content_type = first_content_type(extractor)?;

    if ["text", "html", "json"]
        .iter()
        .any(|kind| content_type.to_lowercase().contains(kind))
    {
        return None;
    }

    // The final URL, so a file behind a redirect is embedded from where it is.
    let url = extractor.uri();

    let code = if content_type.starts_with("video/") || content_type == "application/mp4" {
        html("video", [("src", url.into()), ("controls", true.into())], None)
    } else if content_type.starts_with("audio/") {
        html("audio", [("src", url.into()), ("controls", true.into())], None)
    } else if content_type.starts_with("image/") {
        html("img", [("src", url.into())], None)
    } else {
        return None;
    };

    Some(EmbedCode::new(code, None, None))
}

fn first_content_type(extractor: &Extractor) -> Option<String> {
    extractor
        .response()
        .headers()
        .iter()
        .find(|(name, _)| name == "content-type")
        .map(|(_, value)| value.clone())
}

/// The description: oEmbed, then the description metas, then the linked data.
pub fn description(extractor: &Extractor) -> Option<String> {
    filled(extractor.oembed().str("description"))
        .or_else(|| {
            filled(extractor.metas().str([
                "og:description",
                "twitter:description",
                "lp:description",
                "description",
                "article:description",
                "dcterms.description",
                "sailthru.description",
                "excerpt",
                "article.summary",
            ]))
        })
        .or_else(|| extractor.linked_data().str("description"))
}

/// The favicon: `shortcut icon`, then `icon`, then `/favicon.ico`.
pub fn favicon(extractor: &Extractor) -> Url {
    let document = extractor.document();

    document
        .link("shortcut icon", &[])
        .or_else(|| document.link("icon", &[]))
        .unwrap_or_else(|| {
            let mut url = extractor.uri().clone();
            url.set_path("/favicon.ico");
            url.set_query(None);
            url.set_fragment(None);
            url
        })
}

/// The feeds linked as `alternate` with a feed type.
pub fn feeds(extractor: &Extractor) -> Vec<Url> {
    FEED_TYPES
        .iter()
        .filter_map(|kind| extractor.document().link("alternate", &[("type", kind)]))
        .collect()
}

/// The big icon: Apple touch icons, then the 144, 96, and 48 pixel icons.
pub fn icon(extractor: &Extractor) -> Option<Url> {
    let document = extractor.document();

    document
        .link("apple-touch-icon-precomposed", &[])
        .or_else(|| document.link("apple-touch-icon", &[]))
        .or_else(|| document.link("icon", &[("sizes", "144x144")]))
        .or_else(|| document.link("icon", &[("sizes", "96x96")]))
        .or_else(|| document.link("icon", &[("sizes", "48x48")]))
}

/// The image: oEmbed, then the image metas, `image_src`, the linked data, and the page itself
/// when it's an image.
pub fn image(extractor: &Extractor) -> Option<Url> {
    let oembed = extractor.oembed();

    oembed
        .url("image")
        .or_else(|| oembed.url("thumbnail"))
        .or_else(|| oembed.url("thumbnail_url"))
        .or_else(|| {
            extractor.metas().url([
                "og:image",
                "og:image:url",
                "og:image:secure_url",
                "twitter:image",
                "twitter:image:src",
                "lp:image",
            ])
        })
        .or_else(|| extractor.document().link("image_src", &[]))
        .or_else(|| extractor.linked_data().url("image.url"))
        .or_else(|| {
            first_content_type(extractor)
                .filter(|content_type| content_type.starts_with("image/"))
                .map(|_| extractor.uri().clone())
        })
}

/// The keywords of the keyword metas and the linked data, in lowercase and without repeats.
pub fn keywords(extractor: &Extractor) -> Vec<String> {
    let metas = extractor.metas();
    let mut tags: Vec<String> = Vec::new();

    for kind in [
        "keywords",
        "og:video:tag",
        "og:article:tag",
        "og:video:tag",
        "og:book:tag",
        "lp.article:section",
        "dcterms.subject",
    ] {
        tags.extend(split_keywords(metas.str_all(kind)));
    }

    tags.extend(split_keywords(extractor.linked_data().str_all("keywords")));

    let mut unique: Vec<String> = Vec::new();

    for tag in tags.into_iter().map(|tag| tag.to_lowercase()) {
        if !tag.is_empty() && tag != "0" && !unique.contains(&tag) {
            unique.push(tag);
        }
    }

    unique
}

fn split_keywords(keywords: Vec<String>) -> Vec<String> {
    keywords
        .iter()
        .flat_map(|keyword| keyword.split(','))
        .map(php_trim)
        .filter(|tag| !tag.is_empty() && *tag != "0" && !tag.ends_with("..."))
        .map(str::to_owned)
        .collect()
}

fn php_trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

/// The language: `<html lang>`, then the language metas, then the linked data.
pub fn language(extractor: &Extractor) -> Option<String> {
    let document = extractor.document();

    filled(document.select(":root").str(Some("lang")))
        .or_else(|| filled(document.select(":root").str(Some("xml:lang"))))
        .or_else(|| filled(extractor.metas().str(["language", "lang", "og:locale", "dc:language"])))
        .or_else(|| {
            filled(
                document
                    .select_with("meta", &[("http-equiv", "content-language")])
                    .str(Some("content")),
            )
        })
        .or_else(|| extractor.linked_data().str("inLanguage"))
}

/// The other languages, from `<link hreflang>`.
pub fn languages(extractor: &Extractor) -> IndexMap<String, Url> {
    let mut languages = IndexMap::new();

    for node in extractor.document().select("link[hreflang]").nodes() {
        let language = node.value().attr("hreflang").unwrap_or_default();
        let href = node.value().attr("href").unwrap_or_default();

        if support::is_empty(&[language, href]) {
            continue;
        }

        if let Some(url) = extractor.resolve_uri(href) {
            languages.insert(language.to_owned(), url);
        }
    }

    languages
}

/// The license: oEmbed `license_url`, then the `copyright` meta.
pub fn license(extractor: &Extractor) -> Option<String> {
    extractor
        .oembed()
        .str("license_url")
        .or_else(|| extractor.metas().str("copyright"))
}

/// The name of the site: oEmbed, the site metas, the home screen name, or the domain.
pub fn provider_name(extractor: &Extractor) -> String {
    filled(extractor.oembed().str("provider_name"))
        .or_else(|| {
            filled(
                extractor
                    .metas()
                    .str(["og:site_name", "dcterms.publisher", "publisher", "article:publisher"]),
            )
        })
        .or_else(|| {
            filled(
                extractor
                    .metas()
                    .str(["application-name", "apple-mobile-web-app-title"]),
            )
        })
        .unwrap_or_else(|| ucfirst(&provider_name_from_host(extractor.uri().host_str().unwrap_or_default())))
}

fn provider_name_from_host(host: &str) -> String {
    static WWW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^www\d*\.").unwrap());

    let host = WWW.replace(host, "");
    let parts: Vec<&str> = host.split('.').rev().collect();

    match parts.len() {
        1 => parts[0].to_owned(),
        2 => parts[1].to_owned(),
        _ => {
            let tld = format!("{}.{}", parts[1], parts[0]);

            if SUFFIXES.contains(&tld.as_str()) {
                parts[2].to_owned()
            } else {
                parts[1].to_owned()
            }
        }
    }
}

fn ucfirst(value: &str) -> String {
    let mut characters = value.chars();

    match characters.next() {
        Some(first) if first.is_ascii() => first.to_ascii_uppercase().to_string() + characters.as_str(),
        Some(first) => first.to_string() + characters.as_str(),
        None => String::new(),
    }
}

/// The URL of the site: oEmbed `provider_url`, then `og:website`, then the root of the host.
pub fn provider_url(extractor: &Extractor) -> Url {
    extractor
        .oembed()
        .url("provider_url")
        .or_else(|| extractor.metas().url("og:website"))
        .unwrap_or_else(|| {
            let mut url = extractor.uri().clone();
            url.set_path("");
            url.set_query(None);
            url.set_fragment(None);
            url
        })
}

/// When the page was published: oEmbed, the date metas, the linked data, a date in the path,
/// and the less reliable metas.
pub fn published_time(extractor: &Extractor) -> Option<ZonedDateTime> {
    let metas = extractor.metas();

    extractor
        .oembed()
        .time("pubdate")
        .or_else(|| {
            metas.time([
                "article:published_time",
                "created",
                "date",
                "datepublished",
                "music:release_date",
                "video:release_date",
                "newsrepublic:publish_date",
            ])
        })
        .or_else(|| extractor.linked_data().time(["pagePublished", "datePublished"]))
        .or_else(|| published_time_from_path(extractor.uri().path()))
        .or_else(|| {
            metas.time([
                "pagerender",
                "pub_date",
                "publication-date",
                "lp.article:published_time",
                "lp.article:modified_time",
                "publish-date",
                "rc.datecreation",
                "timestamp",
                "sailthru.date",
                "article:modified_time",
                "dcterms.date",
            ])
        })
}

fn published_time_from_path(path: &str) -> Option<ZonedDateTime> {
    static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/((?:19|20)\d{2})/([0-1]?\d)/([0-3]?\d)/").unwrap());

    let captures = DATE.captures(path)?;
    let year: i16 = captures[1].parse().ok()?;
    let month: i8 = captures[2].parse().ok()?;
    let day: i8 = captures[3].parse().ok()?;

    // PHP's date_create_from_format() rolls invalid dates over, like 2020/02/31 to March 2.
    let date = Date::new(year, 1, 1).ok()?;
    let date = date
        .checked_add(
            laravel::time::Span::new()
                .months(i64::from(month) - 1)
                .days(i64::from(day) - 1),
        )
        .ok()?;

    date.to_zoned_datetime(TimeZone::UTC).ok()
}

/// Where a `<meta http-equiv="refresh">` points to.
pub fn redirect(extractor: &Extractor) -> Option<Url> {
    static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)url=(.+)$").unwrap());

    let content = extractor
        .document()
        .select_with("meta", &[("http-equiv", "refresh")])
        .str(Some("content"))?;

    let target = URL.captures(&content)?.get(1)?.as_str().trim_matches(['\'', '"']);

    if !support::is_http(target) {
        return None;
    }

    extractor.resolve_uri(target)
}

/// The title: oEmbed, then the title metas, then `<title>`.
pub fn title(extractor: &Extractor) -> Option<String> {
    filled(extractor.oembed().str("title"))
        .or_else(|| {
            filled(extractor.metas().str([
                "og:title",
                "twitter:title",
                "lp:title",
                "dcterms.title",
                "article:title",
                "headline",
                "article.headline",
                "parsely-title",
            ]))
        })
        .or_else(|| extractor.document().title())
}

/// The canonical URL: oEmbed `url` or `web_page`, then the URL that answered.
pub fn url(extractor: &Extractor) -> Url {
    let oembed = extractor.oembed();

    oembed
        .url("url")
        .or_else(|| oembed.url("web_page"))
        .unwrap_or_else(|| extractor.uri().clone())
}

fn extension(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or_default();

    match file.rsplit_once('.') {
        Some((_, extension)) => extension.to_owned(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_names_come_from_the_host() {
        assert_eq!(provider_name_from_host("www.bbc.co.uk"), "bbc");
        assert_eq!(provider_name_from_host("www2.example.com"), "example");
        assert_eq!(provider_name_from_host("localhost"), "localhost");
        assert_eq!(provider_name_from_host("blog.example.com"), "example");
    }

    #[test]
    fn dates_in_paths() {
        let date = published_time_from_path("/2013/09/06/dave-ross/").unwrap();
        assert_eq!(date.strftime("%Y-%m-%d").to_string(), "2013-09-06");
        assert!(published_time_from_path("/no/date/").is_none());
    }

    #[test]
    fn keywords_split_and_filter() {
        let tags = split_keywords(vec!["Uno, dos ,tres...,0, ".to_owned()]);
        assert_eq!(tags, vec!["Uno".to_owned(), "dos".to_owned()]);
    }
}
