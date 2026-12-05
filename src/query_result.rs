//! The elements that a [`Document`](crate::Document) query matched.

use scraper::ElementRef;
use url::Url;

use crate::support;

/// The result of [`Document::select`](crate::Document::select), with helpers to read text,
/// numbers, and URLs from the first element or from all of them.
#[derive(Debug, Clone)]
pub struct QueryResult<'a> {
    nodes: Vec<ElementRef<'a>>,
    base_url: &'a Url,
}

impl<'a> QueryResult<'a> {
    pub(crate) fn new(nodes: Vec<ElementRef<'a>>, base_url: &'a Url) -> Self {
        Self { nodes, base_url }
    }

    /// The first element.
    pub fn node(&self) -> Option<ElementRef<'a>> {
        self.nodes.first().copied()
    }

    /// Every element.
    pub fn nodes(&self) -> &[ElementRef<'a>] {
        &self.nodes
    }

    /// Keep the elements for which the callback returns `true`.
    pub fn filter(mut self, callback: impl Fn(&ElementRef<'a>) -> bool) -> Self {
        self.nodes.retain(|node| callback(node));
        self
    }

    /// An attribute of the first element, or its text when `attribute` is `None`.
    pub fn get(&self, attribute: Option<&str>) -> Option<String> {
        self.node().and_then(|node| read(node, attribute))
    }

    /// The attribute, or the text, of every element, skipping empty values.
    pub fn get_all(&self, attribute: Option<&str>) -> Vec<String> {
        self.nodes
            .iter()
            .filter_map(|node| read(*node, attribute))
            .filter(|value| !value.is_empty())
            .collect()
    }

    /// Like [`get`](Self::get), cleaned of tags, entities, and extra whitespace.
    pub fn str(&self, attribute: Option<&str>) -> Option<String> {
        support::clean(&self.get(attribute)?, false)
    }

    /// Like [`get_all`](Self::get_all), cleaned.
    pub fn str_all(&self, attribute: Option<&str>) -> Vec<String> {
        self.get_all(attribute)
            .iter()
            .filter_map(|value| support::clean(value, false))
            .collect()
    }

    /// The value as a whole number, when it's numeric.
    pub fn int(&self, attribute: Option<&str>) -> Option<i64> {
        support::numeric(&self.get(attribute)?).map(|number| number as i64)
    }

    /// The value as an absolute URL, resolved against the page.
    pub fn url(&self, attribute: Option<&str>) -> Option<Url> {
        let value = self.get(attribute)?;

        if value.is_empty() || !support::is_http(&value) {
            return None;
        }

        support::resolve_uri(self.base_url, &value)
    }
}

fn read(node: ElementRef<'_>, attribute: Option<&str>) -> Option<String> {
    match attribute {
        Some(name) => node
            .value()
            .attrs()
            .find(|(attribute, _)| *attribute == name)
            .map(|(_, value)| value.to_owned()),
        None => Some(node.text().collect()),
    }
}
