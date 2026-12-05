//! The page's oEmbed data: discovered from the page, or from the list of known providers.

use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use serde_json::{Map, Value};
use url::Url;

use crate::api::{Keys, Source, path};
use crate::http::Crawler;
use crate::{Extractor, support};

const LINK_TYPES: [&str; 4] = [
    "application/json+oembed",
    "text/json+oembed",
    "application/xml+oembed",
    "text/xml+oembed",
];

#[derive(Deserialize)]
struct Provider {
    endpoint: String,
    patterns: Vec<String>,
}

static PROVIDERS: LazyLock<Vec<(String, Vec<Regex>)>> = LazyLock::new(|| {
    let providers: Vec<Provider> = serde_json::from_str(include_str!("../resources/oembed.json"))
        .expect("the bundled oEmbed providers are valid JSON");

    providers
        .into_iter()
        .map(|provider| {
            let patterns = provider
                .patterns
                .iter()
                .filter_map(|pattern| {
                    // Every bundled pattern is `|...|i`.
                    let body = pattern.strip_prefix('|')?.strip_suffix("|i")?;
                    Regex::new(&format!("(?i){body}")).ok()
                })
                .collect();

            (provider.endpoint, patterns)
        })
        .collect()
});

/// The oEmbed endpoint to request, with the values the response may leave out.
#[derive(Debug, Clone)]
pub struct Endpoint {
    /// The URL to request, with its query.
    pub url: Url,
    /// Values for keys the response doesn't have, like PHP's `$defaults`.
    pub defaults: Map<String, Value>,
}

impl Endpoint {
    /// An endpoint without defaults.
    pub fn new(url: Url) -> Self {
        Self {
            url,
            defaults: Map::new(),
        }
    }

    /// Add a default value.
    #[must_use]
    pub fn default_value(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.defaults.insert(key.to_owned(), value.into());
        self
    }
}

/// The oEmbed data of a page, like `Embed\OEmbed`.
///
/// ```no_run
/// # async fn example() -> laravel::Result<()> {
/// use embed::Source;
///
/// let info = embed::get("https://www.youtube.com/watch?v=eiHXASgRTcA").await?;
///
/// let html = info.oembed().html("html");
/// let author = info.oembed().str("author_name");
/// # Ok(()) }
/// ```
#[derive(Debug, Clone)]
pub struct OEmbed {
    data: Value,
    endpoint: Option<Url>,
    base_url: Url,
}

impl OEmbed {
    /// oEmbed data read from an endpoint.
    pub fn new(data: Map<String, Value>, endpoint: Option<Url>, base_url: Url) -> Self {
        Self {
            data: Value::Object(data),
            endpoint,
            base_url,
        }
    }

    /// No oEmbed data.
    pub fn empty(base_url: Url) -> Self {
        Self::new(Map::new(), None, base_url)
    }

    /// Every value of the response.
    pub fn all(&self) -> &Map<String, Value> {
        self.data.as_object().expect("oEmbed data is always a map")
    }

    /// Whether there is no oEmbed data.
    pub fn is_empty(&self) -> bool {
        self.all().is_empty()
    }

    /// The endpoint that was requested, if one was found.
    pub fn endpoint(&self) -> Option<&Url> {
        self.endpoint.as_ref()
    }

    /// The query of a provider endpoint: `url`, `format=json`, and the
    /// `oembed:query_parameters` setting, like `getOembedQueryParameters()`.
    pub fn query_parameters(extractor: &Extractor, url: &str) -> Vec<(String, String)> {
        support::merge_query(
            vec![
                ("url".to_owned(), url.to_owned()),
                ("format".to_owned(), "json".to_owned()),
            ],
            &setting_parameters(extractor),
        )
    }

    /// Find the endpoint for a page the default way: a `<link>` to an oEmbed endpoint in the
    /// page, or else a known provider matching the final URL or the requested one.
    pub fn detect_endpoint(extractor: &Extractor) -> Option<Endpoint> {
        let document = extractor.document();

        let link = LINK_TYPES
            .iter()
            .find_map(|kind| document.link("alternate", &[("type", kind)]));

        let Some(mut url) = link else {
            return Self::detect_endpoint_from_providers(extractor);
        };

        let query = support::merge_query(
            support::parse_query(url.query().unwrap_or_default()),
            &setting_parameters(extractor),
        );
        let query = support::http_build_query(query);
        url.set_query((!query.is_empty()).then_some(query.as_str()));

        Some(Endpoint::new(url))
    }

    /// Find a known provider for the final URL, then for the requested URL.
    pub fn detect_endpoint_from_providers(extractor: &Extractor) -> Option<Endpoint> {
        let url = extractor.uri().to_string();

        if let Some(endpoint) = Self::endpoint_for(extractor, &url) {
            return Some(Endpoint::new(endpoint));
        }

        let initial = extractor.request_uri().to_string();

        if initial != url
            && let Some(endpoint) = Self::endpoint_for(extractor, &initial)
        {
            return Some(Endpoint::new(endpoint).default_value("url", initial));
        }

        None
    }

    /// The endpoint of the known provider whose patterns match a URL.
    pub fn provider_endpoint(url: &str) -> Option<&'static str> {
        PROVIDERS
            .iter()
            .find(|(_, patterns)| patterns.iter().any(|pattern| pattern.is_match(url)))
            .map(|(endpoint, _)| endpoint.as_str())
            .filter(|endpoint| !endpoint.is_empty())
    }

    fn endpoint_for(extractor: &Extractor, url: &str) -> Option<Url> {
        let mut endpoint = Url::parse(Self::provider_endpoint(url)?).ok()?;
        let query = support::http_build_query(Self::query_parameters(extractor, url));
        endpoint.set_query(Some(&query));

        Some(endpoint)
    }

    /// Request an endpoint and read its JSON or XML, like `OEmbed::fetchData()`.
    ///
    /// A refused endpoint gives no data, like the PHP version. A failed request gives no data
    /// either, and is [reported](https://laravel.com/rust/docs/errors).
    pub async fn fetch(crawler: &Crawler, endpoint: &Endpoint) -> Map<String, Value> {
        let response = match crawler.get(&endpoint.url).await {
            Ok(response) => response,
            Err(error) => {
                if !error.is_blocked() {
                    laravel::report(laravel::Error::msg(error.to_string()));
                }
                return Map::new();
            }
        };

        let body = response.text();

        let data = if is_xml(&endpoint.url) {
            extract_xml(&body)
        } else {
            extract_json(&body)
        };

        if data.is_empty() {
            return data;
        }

        let mut data = data;
        for (key, value) in &endpoint.defaults {
            if !data.contains_key(key) {
                data.insert(key.clone(), value.clone());
            }
        }

        data
    }
}

impl Source for OEmbed {
    fn get(&self, keys: impl Keys) -> Option<Value> {
        path(&self.data, &keys.keys())
    }

    fn base_url(&self) -> &Url {
        &self.base_url
    }
}

fn setting_parameters(extractor: &Extractor) -> Vec<(String, String)> {
    match extractor.setting("oembed:query_parameters") {
        Some(Value::Object(map)) => map
            .iter()
            .filter_map(|(key, value)| Some((key.clone(), crate::api::scalar_text(value.clone())?)))
            .collect(),
        _ => Vec::new(),
    }
}

fn is_xml(url: &Url) -> bool {
    let extension = url.path().rsplit('/').next().unwrap_or_default();
    if extension
        .rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("xml"))
    {
        return true;
    }

    support::query_value(url, "format").is_some_and(|format| format.eq_ignore_ascii_case("xml"))
}

fn extract_json(body: &str) -> Map<String, Value> {
    match serde_json::from_str::<Value>(body) {
        Ok(Value::Object(map)) => map,
        Ok(Value::Array(items)) => items
            .into_iter()
            .enumerate()
            .map(|(index, value)| (index.to_string(), value))
            .collect(),
        _ => Map::new(),
    }
}

fn extract_xml(body: &str) -> Map<String, Value> {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    static DOCTYPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^<!DOCTYPE[^>]*>").unwrap());

    let body = DOCTYPE.replace(body, "");
    let mut reader = Reader::from_str(&body);
    let mut data = Map::new();
    let mut depth = 0usize;
    let mut name = String::new();
    let mut text = String::new();
    let mut root = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                depth += 1;
                root = true;
                if depth == 2 {
                    name = String::from_utf8_lossy(element.local_name().as_ref()).into_owned();
                    text.clear();
                }
            }
            Ok(Event::Empty(element)) => {
                if depth == 1 {
                    let name = String::from_utf8_lossy(element.local_name().as_ref()).into_owned();
                    data.insert(name, Value::String(String::new()));
                } else if depth == 0 {
                    root = true;
                }
            }
            Ok(Event::Text(content)) if depth == 2 => {
                if let Ok(content) = content.decode() {
                    text.push_str(
                        &quick_xml::escape::unescape(&content)
                            .map(|text| text.into_owned())
                            .unwrap_or_else(|_| content.into_owned()),
                    );
                }
            }
            Ok(Event::GeneralRef(reference)) if depth == 2 => {
                if let Ok(entity) = reference.decode() {
                    let entity = format!("&{entity};");
                    text.push_str(
                        &quick_xml::escape::unescape(&entity)
                            .map(|text| text.into_owned())
                            .unwrap_or(entity),
                    );
                }
            }
            Ok(Event::CData(content)) if depth == 2 => {
                text.push_str(&String::from_utf8_lossy(&content));
            }
            Ok(Event::End(_)) => {
                if depth == 2 {
                    let mut value = text.trim().to_owned();
                    if value.to_lowercase().starts_with("<![cdata[") && value.len() >= 12 {
                        value = value[9..value.len() - 3].to_owned();
                    }
                    data.insert(std::mem::take(&mut name), Value::String(value));
                }
                depth = depth.saturating_sub(1);
            }
            Ok(Event::Eof) => break,
            Err(_) => return Map::new(),
            _ => {}
        }
    }

    if !root {
        return Map::new();
    }

    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn providers_compile_and_match() {
        let compiled: usize = PROVIDERS.iter().map(|(_, patterns)| patterns.len()).sum();
        assert_eq!(compiled, 742, "every bundled pattern compiles");
        assert_eq!(
            OEmbed::provider_endpoint("https://www.youtube.com/watch?v=eiHXASgRTcA"),
            Some("https://www.youtube.com/oembed")
        );
        assert_eq!(OEmbed::provider_endpoint("https://example.com/"), None);
    }

    #[test]
    fn xml_responses_become_maps() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
            <oembed><type>video</type><title>Hola &amp; adiós</title><html><![CDATA[<iframe src="x"></iframe>]]></html><width>640</width></oembed>"#;
        let data = extract_xml(xml);

        assert_eq!(data["type"], "video");
        assert_eq!(data["title"], "Hola & adiós");
        assert_eq!(data["html"], r#"<iframe src="x"></iframe>"#);
        assert_eq!(data["width"], "640");
        assert!(extract_xml("no xml").is_empty());
    }
}
