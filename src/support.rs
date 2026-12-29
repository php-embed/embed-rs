//! Helpers shared by the extractor, the detectors, and the adapters.
//!
//! They are the Rust side of `src/functions.php` in php-embed/Embed.

use std::sync::LazyLock;

use jiff::{Timestamp, ZonedDateTime, civil, tz::TimeZone};
use regex::Regex;
use url::Url;

/// Clean a text: decode entities, strip tags, and collapse whitespace.
///
/// With `allow_html`, the tags and entities stay as they are and only the whitespace collapses.
/// Returns `None` when nothing is left, like `Embed\clean()`.
pub fn clean(value: &str, allow_html: bool) -> Option<String> {
    static LOOSE_LT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<([\d\s=]|$)").unwrap());
    static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

    let mut value = value.trim().to_owned();

    if !allow_html {
        value = html_escape::decode_html_entities(&value).into_owned();
        // A "<" before a digit, a space, or "=" (like "=<250A") is plain text.
        value = LOOSE_LT.replace_all(&value, "\u{E000}$1").into_owned();
        value = strip_tags(&value);
        value = value.replace('\u{E000}', "<");
    }

    let value = SPACES.replace_all(&value, " ");
    let value = value.trim();

    (!value.is_empty()).then(|| value.to_owned())
}

/// Remove HTML tags and comments, the way PHP's `strip_tags()` does.
pub fn strip_tags(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut chars = value.char_indices().peekable();
    let mut in_tag = false;
    let mut quote: Option<char> = None;

    while let Some((index, char)) = chars.next() {
        if in_tag {
            match (quote, char) {
                (Some(open), c) if c == open => quote = None,
                (Some(_), _) => {}
                (None, '"' | '\'') => quote = Some(char),
                (None, '>') => in_tag = false,
                _ => {}
            }
            continue;
        }

        if char == '<' {
            if value[index..].starts_with("<!--") {
                match value[index + 4..].find("-->") {
                    Some(end) => {
                        let stop = index + 4 + end + 3;
                        while chars.peek().is_some_and(|(next, _)| *next < stop) {
                            chars.next();
                        }
                    }
                    None => break,
                }
                continue;
            }
            in_tag = true;
            continue;
        }

        output.push(char);
    }

    output
}

/// An attribute value for [`html`].
#[derive(Debug, Clone, PartialEq)]
pub enum Attribute {
    /// Leave the attribute out.
    Skip,
    /// Write the attribute with no value (`allowfullscreen`).
    Flag,
    /// Write the attribute with this value, escaped.
    Value(String),
}

impl From<&str> for Attribute {
    fn from(value: &str) -> Self {
        Self::Value(value.to_owned())
    }
}

impl From<String> for Attribute {
    fn from(value: String) -> Self {
        Self::Value(value)
    }
}

impl From<&String> for Attribute {
    fn from(value: &String) -> Self {
        Self::Value(value.clone())
    }
}

impl From<&Url> for Attribute {
    fn from(value: &Url) -> Self {
        Self::Value(value.to_string())
    }
}

impl From<Url> for Attribute {
    fn from(value: Url) -> Self {
        Self::Value(value.to_string())
    }
}

impl From<i64> for Attribute {
    fn from(value: i64) -> Self {
        Self::Value(value.to_string())
    }
}

impl From<bool> for Attribute {
    fn from(value: bool) -> Self {
        if value { Self::Flag } else { Self::Skip }
    }
}

impl<T: Into<Attribute>> From<Option<T>> for Attribute {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Skip, Into::into)
    }
}

/// Build an HTML tag, like `Embed\html()`.
///
/// ```
/// use embed_kit::support::html;
///
/// let code = html("iframe", [("src", "https://example.com/embed".into()), ("width", 640.into())], None);
///
/// assert_eq!(code, r#"<iframe src="https://example.com/embed" width="640"></iframe>"#);
/// ```
pub fn html<'a>(
    tag: &str,
    attributes: impl IntoIterator<Item = (&'a str, Attribute)>,
    content: Option<&str>,
) -> String {
    let mut html = format!("<{tag}");

    for (name, value) in attributes {
        match value {
            Attribute::Skip => {}
            Attribute::Flag => {
                html.push(' ');
                html.push_str(name);
            }
            Attribute::Value(value) => {
                html.push_str(&format!(" {name}=\"{}\"", escape(&value)));
            }
        }
    }

    if tag == "img" {
        return format!("{html} />");
    }

    format!("{html}>{}</{tag}>", content.unwrap_or_default())
}

/// Escape a value like PHP's `htmlspecialchars()` with its default flags.
pub fn escape(value: &str) -> String {
    let mut output = String::with_capacity(value.len());

    for char in value.chars() {
        match char {
            '&' => output.push_str("&amp;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#039;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            _ => output.push(char),
        }
    }

    output
}

/// Whether a URL string uses `http` or `https`, or has no scheme at all.
pub fn is_http(uri: &str) -> bool {
    static SCHEME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\w+):").unwrap());

    match SCHEME.captures(uri) {
        Some(captures) => matches!(captures[1].to_lowercase().as_str(), "http" | "https"),
        None => true,
    }
}

/// Resolve a URL found in a page against the page's URL, like `Embed\resolveUri()`.
///
/// Unlike RFC 3986, it drops the fragment, collapses repeated slashes, and removes
/// `;jsessionid=` from the path, as the PHP version does.
pub fn resolve_uri(base: &Url, uri: &str) -> Option<Url> {
    static SCHEME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z][a-zA-Z0-9+.-]*:").unwrap());

    let uri = uri.trim();
    let (uri, _fragment) = uri.split_once('#').unwrap_or((uri, ""));

    if SCHEME.is_match(uri) && !uri.starts_with("//") {
        let mut url = Url::parse(uri).ok()?;
        if !url.has_host() {
            return Some(url);
        }
        let path = clean_path(url.path());
        url.set_path(&path);
        url.set_fragment(None);
        return Some(url);
    }

    let (rest, query) = match uri.split_once('?') {
        Some((rest, query)) => (rest, Some(query)),
        None => (uri, None),
    };

    let (authority, path) = match rest.strip_prefix("//") {
        Some(rest) => match rest.find('/') {
            Some(slash) => (Some(&rest[..slash]), &rest[slash..]),
            None => (Some(rest), ""),
        },
        None => (None, rest),
    };

    // Only a query or a fragment: it refers to the base document.
    let same_document = authority.is_none() && path.is_empty();
    let mut path = clean_path(&if same_document {
        base.path().to_owned()
    } else {
        resolve_path(base.path(), path)
    });
    let query = if same_document && query.is_none_or(str::is_empty) {
        base.query()
    } else {
        query
    };
    if !path.starts_with('/') {
        path.insert(0, '/');
    }
    let authority = match authority {
        Some(authority) => authority.to_owned(),
        None => match (base.host_str(), base.port()) {
            (Some(host), Some(port)) => format!("{}:{port}", bracket(host, base)),
            (Some(host), None) => bracket(host, base),
            (None, _) => return None,
        },
    };

    let mut text = format!("{}://{authority}{path}", base.scheme());
    if let Some(query) = query {
        text.push('?');
        text.push_str(query);
    }

    Url::parse(&text).ok()
}

fn bracket(host: &str, base: &Url) -> String {
    match base.host() {
        Some(url::Host::Ipv6(_)) => format!("[{host}]"),
        _ => host.to_owned(),
    }
}

/// Resolve a relative path against a base path, like `Embed\resolvePath()`.
pub fn resolve_path(base: &str, path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }

    if path.starts_with('/') {
        return path.to_owned();
    }

    let base = if base.ends_with('/') {
        base
    } else {
        base.rfind('/').map_or("", |position| &base[..position])
    };

    let joined = format!("{base}/{path}");
    let mut absolutes: Vec<&str> = Vec::new();

    for part in joined.split('/').filter(|part| !part.is_empty()) {
        match part {
            "." => {}
            ".." => {
                absolutes.pop();
            }
            part => absolutes.push(part),
        }
    }

    let mut resolved = absolutes.join("/");
    let last = path.rsplit('/').next().unwrap_or("");

    // A path ending in "/", "/." or "/.." is a directory: keep its trailing slash.
    if !absolutes.is_empty() && matches!(last, "" | "." | "..") {
        resolved.push('/');
    }

    resolved
}

/// Collapse repeated slashes and drop `;jsessionid=`, like `Embed\cleanPath()`.
pub fn clean_path(path: &str) -> String {
    static SLASHES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/{2,}").unwrap());
    static SESSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(.*)(;jsessionid=.*)$").unwrap());

    if path.is_empty() {
        return "/".to_owned();
    }

    let path = SLASHES.replace_all(path, "/").into_owned();

    if path.contains(";jsessionid=") {
        return SESSION.replace(&path, "$1").into_owned();
    }

    path
}

/// Whether a path matches a pattern with `*` wildcards, ignoring case, like `Embed\matchPath()`.
pub fn match_path(pattern: &str, subject: &str) -> bool {
    let pattern = regex::escape(pattern).replace(r"\*", ".*");

    Regex::new(&format!("(?i)^{pattern}$")).is_ok_and(|regex| regex.is_match(subject))
}

/// The directory of a path at a position, starting at 0, like `Embed\getDirectory()`.
pub fn get_directory(path: &str, position: usize) -> Option<String> {
    path.split('/').nth(position + 1).map(str::to_owned)
}

/// Build a query string like PHP's `http_build_query()`.
pub fn http_build_query<K: AsRef<str>, V: AsRef<str>>(pairs: impl IntoIterator<Item = (K, V)>) -> String {
    pairs
        .into_iter()
        .map(|(key, value)| format!("{}={}", urlencode(key.as_ref()), urlencode(value.as_ref())))
        .collect::<Vec<_>>()
        .join("&")
}

/// Encode a text like PHP's `urlencode()`: spaces become `+`.
pub fn urlencode(value: &str) -> String {
    encode(value, true)
}

/// Encode a text like PHP's `rawurlencode()`: spaces become `%20`.
pub fn rawurlencode(value: &str) -> String {
    encode(value, false)
}

fn encode(value: &str, plus: bool) -> String {
    let mut encoded = String::with_capacity(value.len());

    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => encoded.push(byte as char),
            b'~' if !plus => encoded.push('~'),
            b' ' if plus => encoded.push('+'),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }

    encoded
}

/// Parse a query string into ordered pairs, like PHP's `parse_str()`.
pub fn parse_query(query: &str) -> Vec<(String, String)> {
    url::form_urlencoded::parse(query.as_bytes()).into_owned().collect()
}

/// The first value of a query parameter.
pub fn query_value(url: &Url, name: &str) -> Option<String> {
    url.query_pairs()
        .filter(|(key, _)| key == name)
        .last()
        .map(|(_, value)| value.into_owned())
}

/// Merge pairs into a query, replacing the keys that already exist, like `array_merge()`.
pub fn merge_query(mut pairs: Vec<(String, String)>, additional: &[(String, String)]) -> Vec<(String, String)> {
    for (key, value) in additional {
        match pairs.iter_mut().find(|(existing, _)| existing == key) {
            Some(pair) => pair.1 = value.clone(),
            None => pairs.push((key.clone(), value.clone())),
        }
    }

    pairs
}

/// Whether a text is numeric, like PHP's `is_numeric()`.
pub fn is_numeric(value: &str) -> bool {
    numeric(value).is_some()
}

/// A numeric text as a number, like PHP's `is_numeric()` followed by a cast.
pub fn numeric(value: &str) -> Option<f64> {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[ \t\n\r\x0B\x0C]*[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?[ \t\n\r\x0B\x0C]*$").unwrap()
    });

    NUMBER.is_match(value).then(|| value.trim().parse().ok()).flatten()
}

/// Parse a date the way `date_create()` does for the formats found on the web.
///
/// Dates with an offset keep it. Dates without one are read in UTC. A text made only of
/// digits is a Unix timestamp. Returns `None` for dates on or before 1970-01-01 00:00:00 UTC,
/// as the PHP version does.
pub fn parse_time(value: &str) -> Option<ZonedDateTime> {
    let value = value.trim();
    let parsed = parse_date_time(value).or_else(|| {
        value
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| value.parse::<i64>().ok())
            .flatten()
            .and_then(|seconds| Timestamp::from_second(seconds).ok())
            .map(|timestamp| timestamp.to_zoned_datetime(TimeZone::UTC))
    })?;

    (parsed.timestamp().as_second() > 0).then_some(parsed)
}

fn parse_date_time(value: &str) -> Option<ZonedDateTime> {
    use jiff::fmt::{rfc2822, strtime};

    if value.is_empty() {
        return None;
    }

    let normalized = value.replace(' ', "T");

    if let Ok(zoned) = value.parse::<ZonedDateTime>() {
        return Some(zoned);
    }

    for candidate in [value, normalized.as_str()] {
        if let Ok(timestamp) = candidate.parse::<Timestamp>() {
            let offset = offset_of(candidate).unwrap_or(jiff::tz::Offset::UTC);
            return Some(timestamp.to_zoned_datetime(TimeZone::fixed(offset)));
        }
    }

    if let Ok(zoned) = rfc2822::parse(value) {
        return Some(zoned);
    }

    for candidate in [value, normalized.as_str()] {
        if let Ok(datetime) = candidate.parse::<civil::DateTime>() {
            return datetime.to_zoned_datetime(TimeZone::UTC).ok();
        }
    }

    if let Ok(date) = value.parse::<civil::Date>() {
        return date.to_zoned_datetime(TimeZone::UTC).ok();
    }

    const WITH_OFFSET: [&str; 6] = [
        "%Y-%m-%d %H:%M:%S %z",
        "%Y-%m-%dT%H:%M:%S%z",
        "%Y-%m-%dT%H:%M:%S%.f%z",
        "%a, %d %b %Y %H:%M:%S %z",
        "%a %b %d %H:%M:%S %z %Y",
        "%d %b %Y %H:%M:%S %z",
    ];

    for format in WITH_OFFSET {
        if let Ok(zoned) = strtime::parse(format, value).and_then(|parsed| parsed.to_zoned_datetime()) {
            return Some(zoned);
        }
    }

    const CIVIL: [&str; 12] = [
        "%Y/%m/%d %H:%M:%S",
        "%Y/%m/%d %H:%M",
        "%Y-%m-%d %H:%M",
        "%B %d, %Y %H:%M",
        "%B %d, %Y",
        "%b %d, %Y",
        "%d %B %Y",
        "%d %b %Y",
        "%a, %d %b %Y %H:%M:%S GMT",
        "%a, %d %b %Y %H:%M:%S UTC",
        "%Y/%m/%d",
        "%m/%d/%Y",
    ];

    for format in CIVIL {
        if let Ok(parsed) = strtime::parse(format, value) {
            if let Ok(datetime) = parsed.to_datetime() {
                return datetime.to_zoned_datetime(TimeZone::UTC).ok();
            }
            if let Ok(date) = parsed.to_date() {
                return date.to_zoned_datetime(TimeZone::UTC).ok();
            }
        }
    }

    None
}

fn offset_of(value: &str) -> Option<jiff::tz::Offset> {
    static OFFSET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([+-])(\d{2}):?(\d{2})$").unwrap());

    if value.ends_with('Z') || value.ends_with('z') {
        return Some(jiff::tz::Offset::UTC);
    }

    let captures = OFFSET.captures(value)?;
    let sign = if &captures[1] == "-" { -1 } else { 1 };
    let hours: i32 = captures[2].parse().ok()?;
    let minutes: i32 = captures[3].parse().ok()?;

    jiff::tz::Offset::from_seconds(sign * (hours * 3600 + minutes * 60)).ok()
}

/// Whether any of the values is empty, like `Embed\isEmpty()`.
pub fn is_empty(values: &[&str]) -> bool {
    values
        .iter()
        .any(|value| value.is_empty() || *value == "0" || *value == "undefined")
}

/// Report a failed request that Embed recovers from, as PHP passes it to the client's logger.
///
/// It is logged with `tracing` and, inside a Laravel Rust application, also passed to
/// [`laravel::report`](https://laravel.com/rust/docs/errors).
pub fn report(error: &crate::EmbedError) {
    tracing::warn!(target: "embed_kit", %error, "request failed");

    #[cfg(feature = "laravel")]
    if laravel::context::Context::current().is_some() {
        laravel::report(laravel::Error::msg(error.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_strips_tags_and_keeps_loose_brackets() {
        assert_eq!(clean("  Hola <b>mundo</b>  ", false).as_deref(), Some("Hola mundo"));
        assert_eq!(clean("=<250A", false).as_deref(), Some("=<250A"));
        assert_eq!(clean("a &amp; b", false).as_deref(), Some("a & b"));
        assert_eq!(clean("<b>x</b>", true).as_deref(), Some("<b>x</b>"));
        assert_eq!(clean("   ", false), None);
    }

    #[test]
    fn resolve_uri_follows_the_php_rules() {
        let base = Url::parse("https://example.com/a/b/c.html?x=1#top").unwrap();

        assert_eq!(
            resolve_uri(&base, "d.png").unwrap().as_str(),
            "https://example.com/a/b/d.png"
        );
        assert_eq!(
            resolve_uri(&base, "../d.png").unwrap().as_str(),
            "https://example.com/a/d.png"
        );
        assert_eq!(resolve_uri(&base, "/x//y").unwrap().as_str(), "https://example.com/x/y");
        assert_eq!(
            resolve_uri(&base, "//cdn.example.com/i.png").unwrap().as_str(),
            "https://cdn.example.com/i.png"
        );
        assert_eq!(
            resolve_uri(&base, "http://other.com/p#f").unwrap().as_str(),
            "http://other.com/p"
        );
        assert_eq!(
            resolve_uri(&base, "/p;jsessionid=123").unwrap().as_str(),
            "https://example.com/p"
        );
    }

    #[test]
    fn match_path_uses_wildcards() {
        assert!(match_path("/photos/*", "/photos/desescribir"));
        assert!(!match_path("/photos/*", "/videos/1"));
        assert!(match_path("/*/*/blob/*", "/a/b/blob/master/x.stl"));
    }

    #[test]
    fn html_builds_tags() {
        let img = html("img", [("src", "a.png".into()), ("alt", Attribute::Skip)], None);
        assert_eq!(img, r#"<img src="a.png" />"#);

        let video = html("video", [("src", "a\"b".into()), ("controls", true.into())], None);
        assert_eq!(video, r#"<video src="a&quot;b" controls></video>"#);
    }

    #[test]
    fn parse_time_reads_common_formats() {
        assert_eq!(
            parse_time("2020-05-19T10:00:00+02:00")
                .unwrap()
                .strftime("%Y-%m-%d %H:%M:%S")
                .to_string(),
            "2020-05-19 10:00:00"
        );
        assert_eq!(
            parse_time("2020-05-19")
                .unwrap()
                .strftime("%Y-%m-%d %H:%M:%S")
                .to_string(),
            "2020-05-19 00:00:00"
        );
        assert_eq!(
            parse_time("Tue, 19 May 2020 10:00:00 GMT")
                .unwrap()
                .strftime("%Y-%m-%d")
                .to_string(),
            "2020-05-19"
        );
        assert!(parse_time("1588888888").is_some());
        assert!(parse_time("not a date").is_none());
        assert!(parse_time("0").is_none());
    }

    #[test]
    fn numbers_follow_is_numeric() {
        assert_eq!(numeric("360"), Some(360.0));
        assert_eq!(numeric(" 1.5"), Some(1.5));
        assert_eq!(numeric("12px"), None);
        assert_eq!(numeric(""), None);
    }
}
