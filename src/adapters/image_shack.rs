use async_trait::async_trait;
use laravel::time::ZonedDateTime;
use serde_json::Value;
use url::Url;

use super::{fetch_json, filled, truthy};
use crate::http::Crawler;
use crate::support::{get_directory, match_path};
use crate::{Adapter, Api, Extractor, Page, Source, detectors};

/// imageshack.com: the images API.
pub struct ImageShack;

#[async_trait]
impl Adapter for ImageShack {
    async fn api(&self, page: &Page, crawler: &Crawler) -> Option<Api> {
        let empty = Some(Api::empty(page.uri.clone()));

        let uri = if match_path("/i/*", page.uri.path()) {
            &page.uri
        } else if match_path("/i/*", page.request_uri.path()) {
            &page.request_uri
        } else {
            return empty;
        };

        let id = get_directory(uri.path(), 1).filter(|id| !id.is_empty() && id != "0");
        let Some(id) = id else {
            return empty;
        };

        let endpoint = Url::parse(&format!("https://api.imageshack.com/v2/images/{id}")).ok()?;
        let data = match fetch_json(crawler, &endpoint, &[]).await {
            Value::Object(mut map) => match map.remove("result") {
                Some(result @ (Value::Object(_) | Value::Array(_))) => result,
                _ => Value::Object(Default::default()),
            },
            _ => Value::Object(Default::default()),
        };

        Some(Api::new(data, Some(endpoint), page.uri.clone()))
    }

    fn author_name(&self, extractor: &Extractor) -> Option<String> {
        filled(extractor.api().str(["owner", "username"])).or_else(|| detectors::author_name(extractor))
    }

    fn author_url(&self, extractor: &Extractor) -> Option<Url> {
        let owner = extractor.api().str(["owner", "username"]);

        if truthy(&owner) {
            return Url::parse(&format!("https://imageshack.com/{}", owner.unwrap_or_default())).ok();
        }

        detectors::author_url(extractor)
    }

    fn description(&self, extractor: &Extractor) -> Option<String> {
        filled(extractor.api().str("description")).or_else(|| detectors::description(extractor))
    }

    fn image(&self, extractor: &Extractor) -> Option<Url> {
        extractor
            .api()
            .url("direct_link")
            .or_else(|| detectors::image(extractor))
    }

    fn provider_name(&self, _extractor: &Extractor) -> String {
        "ImageShack".to_owned()
    }

    fn published_time(&self, extractor: &Extractor) -> Option<ZonedDateTime> {
        extractor
            .api()
            .time("creation_date")
            .or_else(|| detectors::published_time(extractor))
    }

    fn title(&self, extractor: &Extractor) -> Option<String> {
        filled(extractor.api().str("title")).or_else(|| detectors::title(extractor))
    }
}
