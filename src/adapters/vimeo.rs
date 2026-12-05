use std::sync::LazyLock;

use regex::Regex;
use url::Url;

use crate::{Adapter, Extractor, detectors};

/// vimeo.com: thumbnails at full size.
pub struct Vimeo;

impl Vimeo {
    /// The full size version of a Vimeo thumbnail.
    pub fn full_size(image: Url) -> Url {
        static SIZE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(?i)^(/video/[^/_]+)_\d+(?:x\d+)?(\.[a-z]+)?$").unwrap());

        let Some(captures) = SIZE.captures(image.path()) else {
            return image;
        };

        let path = format!(
            "{}{}",
            &captures[1],
            captures.get(2).map_or("", |extension| extension.as_str())
        );
        let mut image = image.clone();
        image.set_path(&path);
        image
    }
}

impl Adapter for Vimeo {
    fn image(&self, extractor: &Extractor) -> Option<Url> {
        let image = detectors::image(extractor)?;

        if image.host_str() != Some("i.vimeocdn.com") {
            return Some(image);
        }

        Some(Self::full_size(image))
    }
}
