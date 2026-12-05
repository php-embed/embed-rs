//! Reading values out of the data that a page, an oEmbed endpoint, or a site's API returns.
//!
//! PHP's `ApiTrait` becomes the [`Source`] trait: every data source (metas, oEmbed, linked data,
//! and the APIs of some adapters) answers `get`, and gets `str`, `str_all`, `html`, `int`, `url`,
//! and `time` for free.

use laravel::time::ZonedDateTime;
use serde_json::{Map, Value};
use url::Url;

use crate::support;

/// One key, or several, for [`Source::get`].
///
/// Accepts `"key"`, `["key", "other"]`, `&["key"][..]`, and `vec!["key"]`.
pub trait Keys {
    /// The keys, in order.
    fn keys(&self) -> Vec<&str>;
}

impl Keys for &str {
    fn keys(&self) -> Vec<&str> {
        vec![self]
    }
}

impl Keys for String {
    fn keys(&self) -> Vec<&str> {
        vec![self.as_str()]
    }
}

impl<const N: usize> Keys for [&str; N] {
    fn keys(&self) -> Vec<&str> {
        self.to_vec()
    }
}

impl Keys for &[&str] {
    fn keys(&self) -> Vec<&str> {
        self.to_vec()
    }
}

impl Keys for Vec<&str> {
    fn keys(&self) -> Vec<&str> {
        self.clone()
    }
}

/// A source of data with the reading helpers of PHP's `ApiTrait`.
pub trait Source {
    /// The raw value for the keys.
    ///
    /// What the keys mean depends on the source: a path into nested data for oEmbed and APIs,
    /// and alternatives tried in order for metas and linked data.
    fn get(&self, keys: impl Keys) -> Option<Value>;

    /// The URL that relative URLs resolve against.
    fn base_url(&self) -> &Url;

    /// The value as clean text, without tags or entities.
    fn str(&self, keys: impl Keys) -> Option<String> {
        scalar_text(first(self.get(keys))?).and_then(|text| support::clean(&text, false))
    }

    /// Every text value, cleaned.
    fn str_all(&self, keys: impl Keys) -> Vec<String> {
        values(self.get(keys))
            .into_iter()
            .filter_map(|value| match value {
                Value::String(text) => support::clean(&text, false),
                _ => None,
            })
            .collect()
    }

    /// The value as HTML, with its whitespace collapsed.
    fn html(&self, keys: impl Keys) -> Option<String> {
        scalar_text(first(self.get(keys))?).and_then(|text| support::clean(&text, true))
    }

    /// The value as a whole number, when it's numeric.
    fn int(&self, keys: impl Keys) -> Option<i64> {
        to_int(&first(self.get(keys))?)
    }

    /// The value as an absolute URL, resolved against the page.
    fn url(&self, keys: impl Keys) -> Option<Url> {
        let Value::String(text) = first(self.get(keys))? else {
            return None;
        };

        // Inner spaces are part of the URL, so they are kept (and later encoded). Tabs and line
        // breaks are removed, as browsers do.
        let text: String = text
            .chars()
            .filter(|char| !matches!(char, '\t' | '\r' | '\n'))
            .collect();
        let text = text.trim();

        if text.is_empty() || !support::is_http(text) {
            return None;
        }

        support::resolve_uri(self.base_url(), text)
    }

    /// The value as a date.
    fn time(&self, keys: impl Keys) -> Option<ZonedDateTime> {
        support::parse_time(&self.str(keys)?)
    }
}

/// The first item of a list, or the value itself, like PHP's `array_shift()` on arrays.
pub(crate) fn first(value: Option<Value>) -> Option<Value> {
    match value? {
        Value::Array(items) => items.into_iter().next(),
        Value::Object(map) if is_list_map(&map) => map.into_iter().next().map(|(_, value)| value),
        Value::Object(map) => map.into_iter().next().map(|(_, value)| value),
        value => Some(value),
    }
}

/// Every item of a list or map, or the value alone, like PHP's `(array)` cast.
pub(crate) fn values(value: Option<Value>) -> Vec<Value> {
    match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => items,
        Some(Value::Object(map)) => map.into_iter().map(|(_, value)| value).collect(),
        Some(value) => vec![value],
    }
}

/// A scalar as text, like PHP's `(string)` cast. Lists and maps have no text.
pub(crate) fn scalar_text(value: Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(true) => Some("1".to_owned()),
        Value::Bool(false) => Some(String::new()),
        _ => None,
    }
}

/// A number or numeric text as a whole number, like `is_numeric()` and `(int)`.
pub(crate) fn to_int(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| number.as_f64().map(|float| float as i64)),
        Value::String(text) => support::numeric(text).map(|float| float as i64),
        _ => None,
    }
}

/// Whether a JSON map's keys are `0`, `1`, `2`..., which PHP treats as a list.
pub(crate) fn is_list_map(map: &Map<String, Value>) -> bool {
    map.keys().enumerate().all(|(index, key)| key == &index.to_string())
}

/// Whether a value is a list in PHP's sense: a JSON array, or a map with keys `0`, `1`...
pub(crate) fn is_list(value: &Value) -> bool {
    match value {
        Value::Array(_) => true,
        Value::Object(map) => is_list_map(map),
        _ => false,
    }
}

/// Follow a path of keys into nested data, like `ApiTrait::get()`.
pub(crate) fn path(data: &Value, keys: &[&str]) -> Option<Value> {
    let mut current = data;

    for key in keys {
        current = match current {
            Value::Object(map) => map.get(*key)?,
            Value::Array(items) => items.get(key.parse::<usize>().ok()?)?,
            _ => return None,
        };

        if current.is_null() {
            return None;
        }
    }

    Some(current.clone())
}

/// The data that an adapter reads from a site's own API, like the `Api` classes of PHP.
#[derive(Debug, Clone)]
pub struct Api {
    data: Value,
    endpoint: Option<Url>,
    base_url: Url,
}

impl Api {
    /// Data from an API endpoint.
    pub fn new(data: Value, endpoint: Option<Url>, base_url: Url) -> Self {
        Self {
            data,
            endpoint,
            base_url,
        }
    }

    /// No data, for pages whose adapter has no API.
    pub fn empty(base_url: Url) -> Self {
        Self::new(Value::Object(Map::new()), None, base_url)
    }

    /// All the data.
    pub fn all(&self) -> &Value {
        &self.data
    }

    /// Whether the API returned nothing.
    pub fn is_empty(&self) -> bool {
        match &self.data {
            Value::Object(map) => map.is_empty(),
            Value::Array(items) => items.is_empty(),
            Value::Null => true,
            _ => false,
        }
    }

    /// The endpoint that was requested, if any.
    pub fn endpoint(&self) -> Option<&Url> {
        self.endpoint.as_ref()
    }
}

impl Source for Api {
    fn get(&self, keys: impl Keys) -> Option<Value> {
        path(&self.data, &keys.keys())
    }

    fn base_url(&self) -> &Url {
        &self.base_url
    }
}
