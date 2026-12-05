use async_trait::async_trait;
use laravel::time::ZonedDateTime;
use url::Url;

use super::{fetch_json, filled, truthy, with_path};
use crate::http::Crawler;
use crate::support::html;
use crate::{Adapter, Api, EmbedCode, Extractor, Page, Source, detectors};

/// gist.github.com: the gist API and its embeddable HTML.
pub struct Gist;

#[async_trait]
impl Adapter for Gist {
    async fn api(&self, page: &Page, crawler: &Crawler) -> Option<Api> {
        let uri = &page.uri;
        let endpoint = with_path(uri, &format!("{}.json", uri.path()));
        let data = fetch_json(crawler, &endpoint, &[]).await;

        Some(Api::new(data, Some(endpoint), uri.clone()))
    }

    fn author_name(&self, extractor: &Extractor) -> Option<String> {
        filled(extractor.api().str("owner")).or_else(|| detectors::author_name(extractor))
    }

    fn author_url(&self, extractor: &Extractor) -> Option<Url> {
        let owner = extractor.api().str("owner");

        if truthy(&owner) {
            return Url::parse(&format!("https://github.com/{}", owner.unwrap_or_default())).ok();
        }

        detectors::author_url(extractor)
    }

    fn published_time(&self, extractor: &Extractor) -> Option<ZonedDateTime> {
        extractor
            .api()
            .time("created_at")
            .or_else(|| detectors::published_time(extractor))
    }

    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        detectors::code(extractor).or_else(|| {
            let api = extractor.api();
            let code = api.html("div")?;
            let stylesheet = api.str("stylesheet")?;

            Some(EmbedCode::new(
                html(
                    "link",
                    [("rel", "stylesheet".into()), ("href", stylesheet.into())],
                    None,
                ) + &code,
                None,
                None,
            ))
        })
    }
}
