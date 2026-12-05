use async_trait::async_trait;
use laravel::time::ZonedDateTime;

use super::{fetch_json, filled, with_path};
use crate::http::Crawler;
use crate::support::{html, match_path};
use crate::{Adapter, Api, EmbedCode, Extractor, Page, Source, detectors};

/// archive.org: the metadata API, and the `/embed/` player.
pub struct Archive;

#[async_trait]
impl Adapter for Archive {
    async fn api(&self, page: &Page, crawler: &Crawler) -> Option<Api> {
        let mut endpoint = page.uri.clone();
        endpoint.set_query(Some("output=json"));
        let data = fetch_json(crawler, &endpoint, &[]).await;

        Some(Api::new(data, Some(endpoint), page.uri.clone()))
    }

    fn title(&self, extractor: &Extractor) -> Option<String> {
        filled(extractor.api().str(["metadata", "title"])).or_else(|| detectors::title(extractor))
    }

    fn description(&self, extractor: &Extractor) -> Option<String> {
        filled(extractor.api().str(["metadata", "extract"])).or_else(|| detectors::description(extractor))
    }

    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        let path = extractor.uri().path();

        if !match_path("/details/*", path) {
            return None;
        }

        let src = with_path(extractor.uri(), &path.replace("/details/", "/embed/"));
        let code = html(
            "iframe",
            [
                ("src", (&src).into()),
                ("width", 640.into()),
                ("height", 480.into()),
                ("style", "border:none".into()),
                ("frameborder", 0.into()),
                ("allowTransparency", "true".into()),
            ],
            None,
        );

        Some(EmbedCode::new(code, Some(640), Some(480)))
    }

    fn author_name(&self, extractor: &Extractor) -> Option<String> {
        filled(extractor.api().str(["metadata", "creator"])).or_else(|| detectors::author_name(extractor))
    }

    fn provider_name(&self, _extractor: &Extractor) -> String {
        "Internet Archive".to_owned()
    }

    fn published_time(&self, extractor: &Extractor) -> Option<ZonedDateTime> {
        ["publicdate", "addeddate", "date"]
            .iter()
            .find_map(|field| extractor.api().time(["metadata", field]))
            .or_else(|| detectors::published_time(extractor))
    }
}
