use url::Url;

use crate::oembed::{Endpoint, OEmbed};
use crate::support::{http_build_query, query_value};
use crate::{Adapter, Extractor, Source};

const ENDPOINT_PAGE: &str = "https://graph.facebook.com/v25.0/oembed_page";
const ENDPOINT_POST: &str = "https://graph.facebook.com/v25.0/oembed_post";
const ENDPOINT_VIDEO: &str = "https://graph.facebook.com/v25.0/oembed_video";

/// facebook.com: Facebook's oEmbed API, with the `facebook:token` setting.
pub struct Facebook;

impl Facebook {
    fn endpoint_by_path(path: &str) -> &'static str {
        if path.starts_with("/video.php") || path.contains("/videos/") || path.contains("/reel/") {
            return ENDPOINT_VIDEO;
        }

        let post = path.starts_with("/photo.php")
            || path.contains("/photos/")
            || path.starts_with("/permalink.php")
            || path.starts_with("/media/")
            || path.starts_with("/questions/")
            || path.starts_with("/notes/")
            || path.contains("/posts/")
            || path.contains("/activity/");

        if post { ENDPOINT_POST } else { ENDPOINT_PAGE }
    }
}

impl Adapter for Facebook {
    fn oembed_endpoint(&self, extractor: &Extractor) -> Option<Endpoint> {
        let mut uri = extractor.uri().clone();

        if uri.path().contains("login")
            && let Some(next) = query_value(&uri, "next").filter(|next| !next.is_empty() && next != "0")
            && let Ok(next) = Url::parse(&next)
        {
            uri = next;
        }

        let mut query = OEmbed::query_parameters(extractor, uri.as_str());
        if let Some(token) = extractor.settings().str("facebook:token") {
            query.push(("access_token".to_owned(), token.to_owned()));
        }

        let mut endpoint = Url::parse(Self::endpoint_by_path(uri.path())).ok()?;
        endpoint.set_query(Some(&http_build_query(query)));

        Some(Endpoint::new(endpoint))
    }

    fn title(&self, extractor: &Extractor) -> Option<String> {
        extractor.oembed().str("title").or_else(|| extractor.document().title())
    }
}
