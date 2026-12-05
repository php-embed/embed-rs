use url::Url;

use crate::oembed::{Endpoint, OEmbed};
use crate::support::http_build_query;
use crate::{Adapter, Extractor};

const ENDPOINT: &str = "https://graph.facebook.com/v25.0/instagram_oembed";

/// instagram.com: Instagram's oEmbed API, with the `instagram:token` setting.
pub struct Instagram;

impl Adapter for Instagram {
    fn oembed_endpoint(&self, extractor: &Extractor) -> Option<Endpoint> {
        let uri = if extractor.uri().path().contains("login") {
            extractor.request_uri()
        } else {
            extractor.uri()
        };

        let mut query = OEmbed::query_parameters(extractor, uri.as_str());
        if let Some(token) = extractor.settings().str("instagram:token") {
            query.push(("access_token".to_owned(), token.to_owned()));
        }

        let mut endpoint = Url::parse(ENDPOINT).ok()?;
        endpoint.set_query(Some(&http_build_query(query)));

        Some(Endpoint::new(endpoint))
    }
}
