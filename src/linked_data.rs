//! The JSON-LD (`<script type="application/ld+json">`) of a page.

use serde_json::{Map, Value};
use url::Url;

use crate::Document;
use crate::api::{Keys, Source, is_list};
use crate::json_ld;

/// The page's linked data, expanded with the schema.org vocabulary.
///
/// Keys are schema.org property names, with dots for nested values: `linked_data.str("name")`
/// or `linked_data.url("image.url")`. Several keys are alternatives, tried in order.
#[derive(Debug, Clone)]
pub struct LinkedData {
    data: Value,
    all: Vec<Value>,
    graph: Option<Vec<Map<String, Value>>>,
    base_url: Url,
}

impl LinkedData {
    /// Read the linked data of a document. `page_url` picks the block whose `mainEntityOfPage`
    /// is the page, when there are several.
    pub fn new(document: &Document, page_url: &Url) -> Self {
        let base_url = document.base_url().clone();
        let blocks = document
            .select_with("script", &[("type", "application/ld+json")])
            .str_all(None);

        let mut data = Value::Object(Map::new());
        let mut all = Vec::new();
        let page_url = page_url.as_str();

        for block in blocks {
            let Ok(json) = serde_json::from_str::<Value>(&block) else {
                continue;
            };

            let nodes = match json {
                Value::Object(ref map) if map.is_empty() => continue,
                Value::Array(ref items) if items.is_empty() => continue,
                Value::Array(items) => items,
                ref value if is_list(value) => match json {
                    Value::Object(map) => map.into_iter().map(|(_, value)| value).collect(),
                    _ => unreachable!("only maps are lists here"),
                },
                Value::Object(map) => vec![Value::Object(map)],
                _ => continue,
            };

            for node in &nodes {
                let Value::Object(map) = node else {
                    continue;
                };

                if data.as_object().is_some_and(Map::is_empty) {
                    data = node.clone();
                } else if let Some(main) = map.get("mainEntityOfPage") {
                    let url = match main {
                        Value::String(url) => url.as_str(),
                        Value::Object(main) => main.get("@id").and_then(Value::as_str).unwrap_or_default(),
                        _ => "",
                    };

                    if !url.is_empty() && url == page_url {
                        data = node.clone();
                    }
                }
            }

            all.extend(nodes);
        }

        let graph = json_ld::expand(&data).ok();

        Self {
            data,
            all,
            graph,
            base_url,
        }
    }

    /// The main node, as the page wrote it.
    pub fn all(&self) -> &Value {
        &self.data
    }

    /// Every node of every block, as the page wrote them.
    pub fn get_all(&self) -> &[Value] {
        &self.all
    }

    /// The expanded nodes, or `None` when the JSON-LD couldn't be expanded.
    pub fn graph(&self) -> Option<&[Map<String, Value>]> {
        self.graph.as_deref()
    }
}

impl Source for LinkedData {
    fn get(&self, keys: impl Keys) -> Option<Value> {
        let graph = self.graph.as_ref()?;

        for key in keys.keys() {
            let subkeys: Vec<&str> = key.split('.').collect();

            for node in graph {
                let value = value_at(&Value::Object(node.clone()), &subkeys);

                match &value {
                    None | Some(Value::Null) | Some(Value::Bool(false)) => {}
                    Some(Value::String(text)) if text.is_empty() => {}
                    Some(Value::Array(items)) if items.is_empty() => {}
                    Some(_) => return value,
                }
            }
        }

        None
    }

    fn base_url(&self) -> &Url {
        &self.base_url
    }
}

fn value_at(node: &Value, keys: &[&str]) -> Option<Value> {
    let mut node = node.clone();

    for key in keys {
        if let Value::Array(items) = node {
            node = items.into_iter().next()?;
        }

        let Value::Object(map) = node else {
            return None;
        };

        if map.contains_key("@value") {
            return None;
        }

        node = map.get(&format!("http://schema.org/{key}"))?.clone();

        if let Value::Array(items) = &node
            && items.len() == 1
        {
            node = items[0].clone();
        }
    }

    detect_value(&node)
}

fn detect_value(value: &Value) -> Option<Value> {
    match value {
        Value::Array(items) => Some(Value::Array(
            items
                .iter()
                .map(|item| detect_value(item).unwrap_or(Value::Null))
                .collect(),
        )),
        Value::String(_) | Value::Number(_) | Value::Bool(_) => Some(value.clone()),
        Value::Object(map) => {
            if let Some(inner) = map.get("@value") {
                return match inner {
                    Value::String(_) | Value::Number(_) | Value::Bool(_) => Some(inner.clone()),
                    _ => None,
                };
            }

            map.get("@id").filter(|id| id.is_string()).cloned()
        }
        Value::Null => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_come_from_the_graph() {
        let html = r#"<script type="application/ld+json">
            {"@context":"https://schema.org","@type":"Article","headline":"Hola","description":"Una descripción",
             "image":{"@type":"ImageObject","url":"https://example.com/a.jpg"},"datePublished":"2020-05-19","keywords":["a","b"]}
        </script>"#;
        let url = Url::parse("https://example.com/").unwrap();
        let document = Document::from_html(html, url.clone());
        let linked_data = LinkedData::new(&document, &url);

        assert_eq!(linked_data.str("description").as_deref(), Some("Una descripción"));
        assert_eq!(
            linked_data.url("image.url").unwrap().as_str(),
            "https://example.com/a.jpg"
        );
        assert_eq!(linked_data.str_all("keywords"), vec!["a".to_owned(), "b".to_owned()]);
        assert!(linked_data.time("datePublished").is_some());
        assert_eq!(linked_data.get_all().len(), 1);
    }
}
