use std::sync::LazyLock;

use async_trait::async_trait;
use laravel::time::ZonedDateTime;
use regex::Regex;
use serde_json::{Map, Value};
use url::Url;

use super::{fetch_json, filled, truthy};
use crate::http::Crawler;
use crate::oembed::{Endpoint, OEmbed};
use crate::support::{get_directory, http_build_query};
use crate::{Adapter, Api, Extractor, Page, Source, detectors};

const ENDPOINT: &str = "https://publish.twitter.com/oembed";

/// twitter.com and x.com: the oEmbed of the status, and the API with `twitter:token`.
pub struct Twitter;

impl Twitter {
    /// The canonical URL of the status, from the requested URL or the one that answered.
    pub fn status_uri(extractor: &Extractor) -> Option<Url> {
        static HOST: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^(?:(?:www|mobile)\.)?(twitter|x)\.com$").unwrap());
        static STATUS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^/([^/]+)/status(?:es)?/(\d+)").unwrap());

        [extractor.request_uri(), extractor.uri()].into_iter().find_map(|uri| {
            let host = uri.host_str().unwrap_or_default().to_lowercase();
            let site = HOST.captures(&host)?[1].to_owned();
            let status = STATUS.captures(uri.path())?;

            Url::parse(&format!("https://{site}.com/{}/status/{}", &status[1], &status[2])).ok()
        })
    }
}

#[async_trait]
impl Adapter for Twitter {
    fn oembed_endpoint(&self, extractor: &Extractor) -> Option<Endpoint> {
        let Some(status) = Self::status_uri(extractor) else {
            return OEmbed::detect_endpoint(extractor);
        };

        let mut endpoint = Url::parse(ENDPOINT).ok()?;
        endpoint.set_query(Some(&http_build_query(OEmbed::query_parameters(
            extractor,
            status.as_str(),
        ))));

        Some(Endpoint::new(endpoint))
    }

    fn oembed_data(&self, extractor: &Extractor, mut data: Map<String, Value>) -> Map<String, Value> {
        if !data.is_empty()
            && !data.contains_key("url")
            && let Some(status) = Self::status_uri(extractor)
        {
            data.insert("url".to_owned(), Value::String(status.to_string()));
        }

        data
    }

    async fn api(&self, page: &Page, crawler: &Crawler) -> Option<Api> {
        let empty = Some(Api::empty(page.uri.clone()));

        let Some(token) = page.settings.str("twitter:token").filter(|token| !token.is_empty()) else {
            return empty;
        };

        let Some(id) = get_directory(page.uri.path(), 2).filter(|id| !id.is_empty() && id != "0") else {
            return empty;
        };

        let endpoint = Url::parse(&format!(
            "https://api.twitter.com/2/tweets/{id}?expansions=author_id,attachments.media_keys&tweet.fields=created_at&media.fields=preview_image_url,url&user.fields=id,name"
        ))
        .ok()?;

        let authorization = format!("Bearer {token}");
        let data = fetch_json(crawler, &endpoint, &[("Authorization", &authorization)]).await;

        Some(Api::new(data, Some(endpoint), page.uri.clone()))
    }

    fn author_name(&self, extractor: &Extractor) -> Option<String> {
        filled(extractor.api().str(["includes", "users", "0", "name"])).or_else(|| detectors::author_name(extractor))
    }

    fn author_url(&self, extractor: &Extractor) -> Option<Url> {
        let username = extractor.api().str(["includes", "users", "0", "username"]);

        if truthy(&username) {
            return Url::parse(&format!("https://twitter.com/{}", username.unwrap_or_default())).ok();
        }

        detectors::author_url(extractor)
    }

    fn description(&self, extractor: &Extractor) -> Option<String> {
        filled(extractor.api().str(["data", "text"])).or_else(|| detectors::description(extractor))
    }

    fn image(&self, extractor: &Extractor) -> Option<Url> {
        let api = extractor.api();

        api.url(["includes", "media", "0", "preview_image_url"])
            .or_else(|| api.url(["includes", "media", "0", "url"]))
            .or_else(|| detectors::image(extractor))
    }

    fn provider_name(&self, _extractor: &Extractor) -> String {
        "Twitter".to_owned()
    }

    fn published_time(&self, extractor: &Extractor) -> Option<ZonedDateTime> {
        extractor
            .api()
            .time(["data", "created_at"])
            .or_else(|| detectors::published_time(extractor))
    }

    fn title(&self, extractor: &Extractor) -> Option<String> {
        if let Some(name) = extractor.api().str(["includes", "users", "0", "name"]) {
            return Some(format!("Tweet by {name}"));
        }

        // After a redirect to a login or migration page the HTML title isn't about the
        // tweet, so use the oEmbed author instead.
        if let Some(status) = Self::status_uri(extractor)
            && !extractor.uri().path().starts_with(status.path())
            && let Some(author) = extractor.oembed().str("author_name")
        {
            return Some(format!("Tweet by {author}"));
        }

        detectors::title(extractor)
    }
}
