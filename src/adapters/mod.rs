//! The adapters for the sites that need more than the generic detection.

mod archive;
mod bandcamp;
mod bilibili;
mod cadena_ser;
mod facebook;
mod flickr;
mod gist;
mod github;
mod google_drive;
mod ideone;
mod image_shack;
mod instagram;
mod kick;
mod net_ease;
mod pinterest;
mod slides;
mod snipplr;
mod tencent_video;
mod twitch;
mod twitter;
mod vimeo;
mod wikipedia;
mod youku;
mod youtube;

use std::sync::Arc;

pub use archive::Archive;
pub use bandcamp::Bandcamp;
pub use bilibili::Bilibili;
pub use cadena_ser::CadenaSer;
pub use facebook::Facebook;
pub use flickr::Flickr;
pub use gist::Gist;
pub use github::Github;
pub use google_drive::GoogleDrive;
pub use ideone::Ideone;
pub use image_shack::ImageShack;
pub use instagram::Instagram;
pub use kick::Kick;
pub use net_ease::NetEase;
pub use pinterest::Pinterest;
pub use slides::Slides;
pub use snipplr::Snipplr;
pub use tencent_video::TencentVideo;
pub use twitch::Twitch;
pub use twitter::Twitter;
pub use vimeo::Vimeo;
pub use wikipedia::Wikipedia;
pub use youku::Youku;
pub use youtube::Youtube;

use serde_json::{Map, Value};
use url::Url;

use crate::Adapter;
use crate::http::Crawler;

/// The bundled adapters with their hosts, in the order of PHP's `ExtractorFactory`.
pub fn defaults() -> Vec<(String, Arc<dyn Adapter>)> {
    let twitter: Arc<dyn Adapter> = Arc::new(Twitter);
    let youku: Arc<dyn Adapter> = Arc::new(Youku);

    vec![
        ("slides.com".to_owned(), Arc::new(Slides) as Arc<dyn Adapter>),
        ("pinterest.com".to_owned(), Arc::new(Pinterest)),
        ("flickr.com".to_owned(), Arc::new(Flickr)),
        ("snipplr.com".to_owned(), Arc::new(Snipplr)),
        ("play.cadenaser.com".to_owned(), Arc::new(CadenaSer)),
        ("ideone.com".to_owned(), Arc::new(Ideone)),
        ("gist.github.com".to_owned(), Arc::new(Gist)),
        ("github.com".to_owned(), Arc::new(Github)),
        ("wikipedia.org".to_owned(), Arc::new(Wikipedia)),
        ("archive.org".to_owned(), Arc::new(Archive)),
        ("facebook.com".to_owned(), Arc::new(Facebook)),
        ("instagram.com".to_owned(), Arc::new(Instagram)),
        ("imageshack.com".to_owned(), Arc::new(ImageShack)),
        ("youtube.com".to_owned(), Arc::new(Youtube)),
        ("vimeo.com".to_owned(), Arc::new(Vimeo)),
        ("twitch.tv".to_owned(), Arc::new(Twitch)),
        ("kick.com".to_owned(), Arc::new(Kick)),
        ("bandcamp.com".to_owned(), Arc::new(Bandcamp)),
        ("twitter.com".to_owned(), twitter.clone()),
        ("x.com".to_owned(), twitter),
        ("bilibili.com".to_owned(), Arc::new(Bilibili)),
        ("youku.com".to_owned(), youku.clone()),
        ("tudou.com".to_owned(), youku),
        ("music.163.com".to_owned(), Arc::new(NetEase)),
        ("v.qq.com".to_owned(), Arc::new(TencentVideo)),
        ("drive.google.com".to_owned(), Arc::new(GoogleDrive)),
    ]
}

/// `GET` a JSON endpoint, like `HttpApiTrait::fetchJSON()`.
///
/// A refused URL, a failed request, or a body that isn't a JSON object or list give an empty
/// map. Failed requests are reported.
pub async fn fetch_json(crawler: &Crawler, url: &Url, headers: &[(&str, &str)]) -> Value {
    match crawler.get_with(url, headers).await {
        Ok(response) => match response.json() {
            Some(value @ (Value::Object(_) | Value::Array(_))) => value,
            _ => Value::Object(Map::new()),
        },
        Err(error) => {
            if !error.is_blocked() {
                laravel::report(laravel::Error::msg(error.to_string()));
            }
            Value::Object(Map::new())
        }
    }
}

/// Whether a text is set, isn't empty, and isn't `"0"`, like PHP's truthy check on strings.
pub(crate) fn truthy(value: &Option<String>) -> bool {
    value.as_deref().is_some_and(|value| !value.is_empty() && value != "0")
}

/// The text if it's set and not only spaces.
pub(crate) fn filled(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.trim().is_empty())
}

/// A URL with another path.
pub(crate) fn with_path(url: &Url, path: &str) -> Url {
    let mut url = url.clone();
    url.set_path(path);
    url
}
