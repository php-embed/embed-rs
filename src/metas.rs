//! The `<meta>` tags of a page.

use serde_json::{Map, Value};
use url::Url;

use crate::Document;
use crate::api::{Keys, Source};

/// Every `<meta>` tag with a `name`, `property`, or `itemprop` and a `content`, grouped by
/// the lowercase name. Each name holds every value, in the order of the page.
#[derive(Debug, Clone)]
pub struct Metas {
    data: Map<String, Value>,
    base_url: Url,
}

impl Metas {
    /// Read the metas of a document.
    pub fn new(document: &Document) -> Self {
        let mut data: Map<String, Value> = Map::new();

        for node in document.select("meta").nodes() {
            let element = node.value();
            let name = ["name", "property", "itemprop"]
                .iter()
                .filter_map(|attribute| element.attr(attribute))
                .find(|value| !value.is_empty());
            let content = element.attr("content").unwrap_or_default();

            if let Some(name) = name
                && !content.is_empty()
            {
                let entry = data
                    .entry(name.to_lowercase())
                    .or_insert_with(|| Value::Array(Vec::new()));

                if let Value::Array(values) = entry {
                    values.push(Value::String(content.to_owned()));
                }
            }
        }

        Self {
            data,
            base_url: document.base_url().clone(),
        }
    }

    /// Every meta, by name.
    pub fn all(&self) -> &Map<String, Value> {
        &self.data
    }
}

impl Source for Metas {
    /// The values of the first name, among the keys, that the page has.
    fn get(&self, keys: impl Keys) -> Option<Value> {
        keys.keys().into_iter().find_map(|key| {
            self.data
                .get(key)
                .filter(|values| values.as_array().is_some_and(|values| !values.is_empty()))
                .cloned()
        })
    }

    fn base_url(&self) -> &Url {
        &self.base_url
    }
}
