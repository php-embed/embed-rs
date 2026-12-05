use crate::{Adapter, Extractor};

/// bandcamp.com: the name of the site.
pub struct Bandcamp;

impl Adapter for Bandcamp {
    fn provider_name(&self, _extractor: &Extractor) -> String {
        "Bandcamp".to_owned()
    }
}
