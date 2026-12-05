use async_trait::async_trait;
use serde_json::Value;

use super::{fetch_json, filled, with_path};
use crate::http::Crawler;
use crate::support::{get_directory, http_build_query, match_path};
use crate::{Adapter, Api, Extractor, Page, Source, detectors};

/// wikipedia.org: the extract of the article, from the MediaWiki API.
pub struct Wikipedia;

#[async_trait]
impl Adapter for Wikipedia {
    async fn api(&self, page: &Page, crawler: &Crawler) -> Option<Api> {
        let uri = &page.uri;

        if !match_path("/wiki/*", uri.path()) {
            return Some(Api::empty(uri.clone()));
        }

        // The title stays encoded, as PHP reads it from the path.
        let titles = get_directory(uri.path(), 1).unwrap_or_default();

        let mut endpoint = with_path(uri, "/w/api.php");
        endpoint.set_query(Some(&http_build_query([
            ("action", "query"),
            ("format", "json"),
            ("continue", ""),
            ("titles", titles.as_str()),
            ("prop", "extracts"),
            ("exchars", "1000"),
        ])));

        let data = fetch_json(crawler, &endpoint, &[]).await;
        let page = data
            .get("query")
            .and_then(|query| query.get("pages"))
            .and_then(|pages| crate::api::values(Some(pages.clone())).into_iter().next())
            .filter(|page| matches!(page, Value::Object(_) | Value::Array(_)))
            .unwrap_or_else(|| Value::Object(Default::default()));

        Some(Api::new(page, Some(endpoint), uri.clone()))
    }

    fn title(&self, extractor: &Extractor) -> Option<String> {
        filled(extractor.api().str("title")).or_else(|| detectors::title(extractor))
    }

    fn description(&self, extractor: &Extractor) -> Option<String> {
        filled(extractor.api().str("extract")).or_else(|| detectors::description(extractor))
    }
}
