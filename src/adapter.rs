//! Adapters: what a site does differently from the generic detection.

use async_trait::async_trait;
use indexmap::IndexMap;
use jiff::ZonedDateTime;
use serde_json::{Map, Value};
use url::Url;

use crate::config::Settings;
use crate::http::Crawler;
use crate::oembed::{Endpoint, OEmbed};
use crate::{Api, EmbedCode, Extractor, detectors};

/// What a site does differently from the generic detection, like the `Adapters\*\Extractor`
/// classes of PHP.
///
/// Every method has a default that runs the generic detection, so an adapter only writes what
/// it changes. To fall back to the generic value, call the function of the same name in
/// [`detectors`], as PHP calls `parent::detect()`.
///
/// ```
/// use embed_kit::{Adapter, Extractor, detectors};
///
/// struct Intranet;
///
/// impl Adapter for Intranet {
///     fn provider_name(&self, extractor: &Extractor) -> String {
///         "Intranet".to_owned()
///     }
///
///     fn title(&self, extractor: &Extractor) -> Option<String> {
///         detectors::title(extractor).map(|title| title.replace(" | Intranet", ""))
///     }
/// }
/// ```
///
/// Register it for a host, and its subdomains, on the [`Embed`](crate::Embed) service:
///
/// ```
/// # use embed_kit::Adapter;
/// # struct Intranet;
/// # impl Adapter for Intranet {}
/// let embed = embed_kit::Embed::default().adapter("intranet.example", Intranet);
/// ```
#[async_trait]
#[allow(unused_variables)]
pub trait Adapter: Send + Sync + 'static {
    /// Rewrite a URL before it is requested, like `Extractor::normalizeUri()`.
    fn normalize_url(&self, url: Url) -> Url {
        url
    }

    /// The oEmbed endpoint of the page, like `OEmbed::detectEndpoint()`.
    fn oembed_endpoint(&self, extractor: &Extractor) -> Option<Endpoint> {
        OEmbed::detect_endpoint(extractor)
    }

    /// Change the oEmbed data after it's fetched, like an overridden `OEmbed::fetchData()`.
    fn oembed_data(&self, extractor: &Extractor, data: Map<String, Value>) -> Map<String, Value> {
        data
    }

    /// Read the site's own API, like the `Api` classes of PHP. `None` means the site has no
    /// API, and `Some(Api::empty(..))` that it has one that returned nothing.
    ///
    /// It receives the [`Page`] instead of the extractor, because the parsed HTML can't be
    /// shared between threads while the request is waiting.
    async fn api(&self, page: &Page, crawler: &Crawler) -> Option<Api> {
        None
    }

    /// The author's name.
    fn author_name(&self, extractor: &Extractor) -> Option<String> {
        detectors::author_name(extractor)
    }

    /// The author's URL.
    fn author_url(&self, extractor: &Extractor) -> Option<Url> {
        detectors::author_url(extractor)
    }

    /// The CMS of the site.
    fn cms(&self, extractor: &Extractor) -> Option<String> {
        detectors::cms(extractor)
    }

    /// The code to embed the page.
    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        detectors::code(extractor)
    }

    /// The description.
    fn description(&self, extractor: &Extractor) -> Option<String> {
        detectors::description(extractor)
    }

    /// The favicon.
    fn favicon(&self, extractor: &Extractor) -> Url {
        detectors::favicon(extractor)
    }

    /// The RSS and Atom feeds.
    fn feeds(&self, extractor: &Extractor) -> Vec<Url> {
        detectors::feeds(extractor)
    }

    /// The big icon.
    fn icon(&self, extractor: &Extractor) -> Option<Url> {
        detectors::icon(extractor)
    }

    /// The main image.
    fn image(&self, extractor: &Extractor) -> Option<Url> {
        detectors::image(extractor)
    }

    /// The keywords, in lowercase and without repeats.
    fn keywords(&self, extractor: &Extractor) -> Vec<String> {
        detectors::keywords(extractor)
    }

    /// The language.
    fn language(&self, extractor: &Extractor) -> Option<String> {
        detectors::language(extractor)
    }

    /// The other languages of the page, with their URLs.
    fn languages(&self, extractor: &Extractor) -> IndexMap<String, Url> {
        detectors::languages(extractor)
    }

    /// The license.
    fn license(&self, extractor: &Extractor) -> Option<String> {
        detectors::license(extractor)
    }

    /// The name of the site.
    fn provider_name(&self, extractor: &Extractor) -> String {
        detectors::provider_name(extractor)
    }

    /// The URL of the site.
    fn provider_url(&self, extractor: &Extractor) -> Url {
        detectors::provider_url(extractor)
    }

    /// When the page was published.
    fn published_time(&self, extractor: &Extractor) -> Option<ZonedDateTime> {
        detectors::published_time(extractor)
    }

    /// Where a `<meta http-equiv="refresh">` redirects to.
    fn redirect(&self, extractor: &Extractor) -> Option<Url> {
        detectors::redirect(extractor)
    }

    /// The title.
    fn title(&self, extractor: &Extractor) -> Option<String> {
        detectors::title(extractor)
    }

    /// The canonical URL.
    fn url(&self, extractor: &Extractor) -> Url {
        detectors::url(extractor)
    }
}

/// What an adapter's [`api`](Adapter::api) knows about the page.
#[derive(Debug, Clone)]
pub struct Page {
    /// The URL that answered, after redirects.
    pub uri: Url,
    /// The URL that was requested.
    pub request_uri: Url,
    /// The status of the response.
    pub status: u16,
    /// The settings.
    pub settings: Settings,
}

/// The generic detection, for sites without an adapter.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultAdapter;

impl Adapter for DefaultAdapter {}
