//! The information extracted from a page.

use std::fmt;
use std::sync::{Arc, OnceLock};

use indexmap::IndexMap;
use jiff::ZonedDateTime;
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::{Value, json};
use url::Url;

use crate::api::scalar_text;
use crate::config::Settings;
use crate::http::Response;
use crate::{Adapter, Api, Document, EmbedCode, LinkedData, Metas, OEmbed, support};

/// A detector registered by the application, like PHP's `addDetector()`.
pub type Detector = Arc<dyn Fn(&Extractor) -> Value + Send + Sync>;

/// The names of the properties, in the order of the PHP `Extractor`.
pub const PROPERTIES: [&str; 19] = [
    "author_name",
    "author_url",
    "cms",
    "code",
    "description",
    "favicon",
    "feeds",
    "icon",
    "image",
    "keywords",
    "language",
    "languages",
    "license",
    "provider_name",
    "provider_url",
    "published_time",
    "redirect",
    "title",
    "url",
];

#[derive(Default)]
struct Cache {
    author_name: OnceLock<Option<String>>,
    author_url: OnceLock<Option<Url>>,
    cms: OnceLock<Option<String>>,
    code: OnceLock<Option<EmbedCode>>,
    description: OnceLock<Option<String>>,
    favicon: OnceLock<Url>,
    feeds: OnceLock<Vec<Url>>,
    icon: OnceLock<Option<Url>>,
    image: OnceLock<Option<Url>>,
    keywords: OnceLock<Vec<String>>,
    language: OnceLock<Option<String>>,
    languages: OnceLock<IndexMap<String, Url>>,
    license: OnceLock<Option<String>>,
    provider_name: OnceLock<String>,
    provider_url: OnceLock<Url>,
    published_time: OnceLock<Option<ZonedDateTime>>,
    redirect: OnceLock<Option<Url>>,
    title: OnceLock<Option<String>>,
    url: OnceLock<Url>,
}

/// The information of a page, like `Embed\Extractor`.
///
/// Every property is detected the first time it's read, and remembered.
///
/// ```no_run
/// # async fn example() -> Result<(), embed_kit::EmbedError> {
/// let info = embed_kit::Embed::new().get("https://www.youtube.com/watch?v=eiHXASgRTcA").await?;
///
/// info.title();          // "Noisy kittens waiting for dinner!"
/// info.description();    // "I've seen your kitten videos..."
/// info.url();            // https://www.youtube.com/watch?v=eiHXASgRTcA
/// info.code();           // the <iframe>, with its width, height and ratio
/// info.image();          // https://i.ytimg.com/vi/eiHXASgRTcA/hqdefault.jpg
/// info.provider_name();  // "YouTube"
/// # Ok(()) }
/// ```
pub struct Extractor {
    request_uri: Url,
    uri: Url,
    response: Response,
    document: Document,
    metas: Metas,
    linked_data: LinkedData,
    oembed: OEmbed,
    api: Api,
    has_api: bool,
    settings: Settings,
    adapter: Arc<dyn Adapter>,
    detectors: IndexMap<String, Detector>,
    cache: Cache,
}

impl fmt::Debug for Extractor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Extractor")
            .field("request_uri", &self.request_uri.as_str())
            .field("uri", &self.uri.as_str())
            .field("status", &self.response.status())
            .field("detectors", &self.detectors.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

macro_rules! cached {
    ($self:ident, $name:ident, $key:literal, $convert:expr) => {
        $self.cache.$name.get_or_init(|| {
            if let Some(value) = $self.custom($key) {
                let convert: fn(&Extractor, Value) -> Option<_> = $convert;
                if let Some(value) = convert($self, value) {
                    return value;
                }
            }

            $self.adapter.$name($self)
        })
    };
}

impl Extractor {
    /// Read a page that was already requested. [`Embed`](crate::Embed) calls this, then
    /// fetches the oEmbed data and the API with [`with_oembed`](Self::with_oembed) and
    /// [`with_api`](Self::with_api).
    pub fn new(request_uri: Url, response: Response, adapter: Arc<dyn Adapter>, settings: Settings) -> Self {
        let uri = response.url().clone();
        let content_type = response.header_line("content-type");
        let document = Document::parse(response.bytes(), Some(&content_type), uri.clone());
        let metas = Metas::new(&document);
        let linked_data = LinkedData::new(&document, &uri);

        Self {
            oembed: OEmbed::empty(uri.clone()),
            api: Api::empty(uri.clone()),
            has_api: false,
            request_uri,
            uri,
            response,
            document,
            metas,
            linked_data,
            settings,
            adapter,
            detectors: IndexMap::new(),
            cache: Cache::default(),
        }
    }

    /// Use this oEmbed data.
    pub fn with_oembed(mut self, oembed: OEmbed) -> Self {
        self.oembed = oembed;
        self.cache = Cache::default();
        self
    }

    /// Use this API data.
    pub fn with_api(mut self, api: Option<Api>) -> Self {
        self.has_api = api.is_some();
        self.api = api.unwrap_or_else(|| Api::empty(self.uri.clone()));
        self.cache = Cache::default();
        self
    }

    /// Add a detector of your own, like PHP's `addDetector()`.
    ///
    /// A detector named like a property (`title`, `image`, ...) replaces the property's
    /// detection when it returns a value of the property's type.
    pub fn add_detector(&mut self, name: &str, detector: impl Fn(&Extractor) -> Value + Send + Sync + 'static) {
        self.detectors.insert(normalize_name(name), Arc::new(detector));
        self.cache = Cache::default();
    }

    pub(crate) fn with_detectors(mut self, detectors: &IndexMap<String, Detector>) -> Self {
        for (name, detector) in detectors {
            self.detectors.insert(name.clone(), detector.clone());
        }
        self
    }

    fn custom(&self, name: &str) -> Option<Value> {
        self.detectors
            .get(name)
            .map(|detector| detector(self))
            .filter(|value| !value.is_null())
    }

    /// The author's name.
    pub fn author_name(&self) -> Option<&str> {
        cached!(self, author_name, "author_name", |_, value| Some(scalar_text(value))).as_deref()
    }

    /// The author's URL.
    pub fn author_url(&self) -> Option<&Url> {
        cached!(self, author_url, "author_url", |e, value| Some(to_url(e, value))).as_ref()
    }

    /// The CMS of the site: `blogspot`, `wordpress`, `mediawiki`, or `opennemas`.
    pub fn cms(&self) -> Option<&str> {
        cached!(self, cms, "cms", |_, value| Some(scalar_text(value))).as_deref()
    }

    /// The code to embed the page.
    pub fn code(&self) -> Option<&EmbedCode> {
        cached!(self, code, "code", |_, value| Some(to_code(value))).as_ref()
    }

    /// The description.
    pub fn description(&self) -> Option<&str> {
        cached!(self, description, "description", |_, value| Some(scalar_text(value))).as_deref()
    }

    /// The favicon. Without one in the page, `/favicon.ico` of the site.
    pub fn favicon(&self) -> &Url {
        cached!(self, favicon, "favicon", to_url)
    }

    /// The RSS and Atom feeds.
    pub fn feeds(&self) -> &[Url] {
        cached!(self, feeds, "feeds", |e, value| Some(to_urls(e, value)))
    }

    /// The big icon, such as the Apple touch icon.
    pub fn icon(&self) -> Option<&Url> {
        cached!(self, icon, "icon", |e, value| Some(to_url(e, value))).as_ref()
    }

    /// The main image.
    pub fn image(&self) -> Option<&Url> {
        cached!(self, image, "image", |e, value| Some(to_url(e, value))).as_ref()
    }

    /// The keywords, in lowercase and without repeats.
    pub fn keywords(&self) -> &[String] {
        cached!(self, keywords, "keywords", |_, value| Some(
            crate::api::values(Some(value))
                .into_iter()
                .filter_map(scalar_text)
                .collect()
        ))
    }

    /// The language, such as `es-VE`.
    pub fn language(&self) -> Option<&str> {
        cached!(self, language, "language", |_, value| Some(scalar_text(value))).as_deref()
    }

    /// The other languages of the page, with their URLs.
    pub fn languages(&self) -> &IndexMap<String, Url> {
        cached!(self, languages, "languages", |e, value| match value {
            Value::Object(map) => Some(
                map.into_iter()
                    .filter_map(|(language, url)| Some((language, to_url(e, url)?)))
                    .collect()
            ),
            _ => None,
        })
    }

    /// The license.
    pub fn license(&self) -> Option<&str> {
        cached!(self, license, "license", |_, value| Some(scalar_text(value))).as_deref()
    }

    /// The name of the site.
    pub fn provider_name(&self) -> &str {
        cached!(self, provider_name, "provider_name", |_, value| scalar_text(value))
    }

    /// The URL of the site.
    pub fn provider_url(&self) -> &Url {
        cached!(self, provider_url, "provider_url", to_url)
    }

    /// When the page was published.
    pub fn published_time(&self) -> Option<&ZonedDateTime> {
        cached!(self, published_time, "published_time", |_, value| Some(
            scalar_text(value).and_then(|text| support::parse_time(&text))
        ))
        .as_ref()
    }

    /// Where a `<meta http-equiv="refresh">` redirects to.
    pub fn redirect(&self) -> Option<&Url> {
        cached!(self, redirect, "redirect", |e, value| Some(to_url(e, value))).as_ref()
    }

    /// The title.
    pub fn title(&self) -> Option<&str> {
        cached!(self, title, "title", |_, value| Some(scalar_text(value))).as_deref()
    }

    /// The canonical URL.
    pub fn url(&self) -> &Url {
        cached!(self, url, "url", to_url)
    }

    /// A property or a detector of your own by name, as JSON, like PHP's `$info->$name`.
    ///
    /// Accepts the Rust names (`provider_name`) and the PHP ones (`providerName`). Returns
    /// `None` when there is no property or detector with that name.
    pub fn get(&self, name: &str) -> Option<Value> {
        let name = normalize_name(name);

        if let Some(detector) = self.detectors.get(&name) {
            let value = detector(self);
            if !PROPERTIES.contains(&name.as_str()) || !value.is_null() {
                return Some(value);
            }
        }

        let value = match name.as_str() {
            "author_name" => json!(self.author_name()),
            "author_url" => json!(self.author_url().map(Url::as_str)),
            "cms" => json!(self.cms()),
            "code" => serde_json::to_value(self.code()).unwrap_or(Value::Null),
            "description" => json!(self.description()),
            "favicon" => json!(self.favicon().as_str()),
            "feeds" => json!(self.feeds().iter().map(Url::as_str).collect::<Vec<_>>()),
            "icon" => json!(self.icon().map(Url::as_str)),
            "image" => json!(self.image().map(Url::as_str)),
            "keywords" => json!(self.keywords()),
            "language" => json!(self.language()),
            "languages" => Value::Object(
                self.languages()
                    .iter()
                    .map(|(language, url)| (language.clone(), json!(url.as_str())))
                    .collect(),
            ),
            "license" => json!(self.license()),
            "provider_name" => json!(self.provider_name()),
            "provider_url" => json!(self.provider_url().as_str()),
            "published_time" => json!(self.published_time().map(format_time)),
            "redirect" => json!(self.redirect().map(Url::as_str)),
            "title" => json!(self.title()),
            "url" => json!(self.url().as_str()),
            _ => return None,
        };

        Some(value)
    }

    /// A setting, like `getSetting()`.
    pub fn setting(&self, key: &str) -> Option<&Value> {
        self.settings.get(key)
    }

    /// Every setting.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The parsed HTML of the page.
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// The `<meta>` tags of the page.
    pub fn metas(&self) -> &Metas {
        &self.metas
    }

    /// The oEmbed data.
    pub fn oembed(&self) -> &OEmbed {
        &self.oembed
    }

    /// The JSON-LD data.
    pub fn linked_data(&self) -> &LinkedData {
        &self.linked_data
    }

    /// The data of the site's API. Empty for sites without one, see [`has_api`](Self::has_api).
    pub fn api(&self) -> &Api {
        &self.api
    }

    /// Whether the site's adapter reads an API.
    pub fn has_api(&self) -> bool {
        self.has_api
    }

    /// The response, after every redirect.
    pub fn response(&self) -> &Response {
        &self.response
    }

    /// The URL that answered, after redirects, like `getUri()`.
    pub fn uri(&self) -> &Url {
        &self.uri
    }

    /// The URL that was requested, like `getRequest()->getUri()`.
    pub fn request_uri(&self) -> &Url {
        &self.request_uri
    }

    /// Resolve a URL found in the page against the page's URL, like `resolveUri()`.
    pub fn resolve_uri(&self, uri: &str) -> Option<Url> {
        support::resolve_uri(&self.uri, uri)
    }

    /// Every property as JSON, with snake_case keys, followed by your own detectors.
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

impl Serialize for Extractor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let extra: Vec<&String> = self
            .detectors
            .keys()
            .filter(|name| !PROPERTIES.contains(&name.as_str()))
            .collect();

        let mut map = serializer.serialize_map(Some(PROPERTIES.len() + extra.len()))?;

        for name in PROPERTIES {
            map.serialize_entry(name, &self.get(name))?;
        }

        for name in extra {
            map.serialize_entry(name, &self.get(name))?;
        }

        map.end()
    }
}

/// A date as RFC 3339 with its offset, as Embed serializes `published_time`.
pub fn format_time(time: &ZonedDateTime) -> String {
    time.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

fn normalize_name(name: &str) -> String {
    let mut normalized = String::with_capacity(name.len() + 4);

    for character in name.chars() {
        if character.is_ascii_uppercase() {
            normalized.push('_');
            normalized.push(character.to_ascii_lowercase());
        } else {
            normalized.push(character);
        }
    }

    normalized
}

fn to_url(extractor: &Extractor, value: Value) -> Option<Url> {
    extractor.resolve_uri(&scalar_text(value)?)
}

fn to_urls(extractor: &Extractor, value: Value) -> Vec<Url> {
    crate::api::values(Some(value))
        .into_iter()
        .filter_map(|value| to_url(extractor, value))
        .collect()
}

fn to_code(value: Value) -> Option<EmbedCode> {
    match value {
        Value::String(html) => Some(EmbedCode::new(html, None, None)),
        Value::Object(map) => {
            let html = map.get("html").and_then(Value::as_str)?.to_owned();
            let width = map.get("width").and_then(crate::api::to_int);
            let height = map.get("height").and_then(crate::api::to_int);
            Some(EmbedCode::new(html, width, height))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_accept_both_styles() {
        assert_eq!(normalize_name("providerName"), "provider_name");
        assert_eq!(normalize_name("provider_name"), "provider_name");
        assert_eq!(normalize_name("publishedTime"), "published_time");
    }
}
