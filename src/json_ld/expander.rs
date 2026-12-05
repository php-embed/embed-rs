use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value};

use super::{DocumentLoader, JsonLdError};
use crate::api::is_list;

const KEYWORDS: [&str; 23] = [
    "@base",
    "@container",
    "@context",
    "@direction",
    "@graph",
    "@id",
    "@import",
    "@included",
    "@index",
    "@json",
    "@language",
    "@list",
    "@nest",
    "@none",
    "@prefix",
    "@propagate",
    "@protected",
    "@reverse",
    "@set",
    "@type",
    "@value",
    "@version",
    "@vocab",
];

fn is_keyword(value: &str) -> bool {
    KEYWORDS.contains(&value)
}

#[derive(Debug, Clone)]
struct Term {
    id: String,
    kind: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct Context {
    vocab: Option<String>,
    language: Option<String>,
    terms: HashMap<String, Term>,
}

/// Expand a JSON-LD node and return every node of its graph as a flat list, with full IRIs
/// as keys (`http://schema.org/name`), like `Embed\JsonLd\Expander::expand()`.
pub fn expand(data: &Value) -> Result<Vec<Map<String, Value>>, JsonLdError> {
    let expanded = expand_element(data, &Context::default())?;
    let mut nodes = Vec::new();

    if let Some(expanded) = expanded {
        walk_nodes(&expanded, &mut nodes);
    }

    Ok(nodes)
}

fn items(value: &Value) -> Vec<&Value> {
    match value {
        Value::Array(items) => items.iter().collect(),
        Value::Object(map) => map.values().collect(),
        _ => Vec::new(),
    }
}

fn expand_element(element: &Value, ctx: &Context) -> Result<Option<Value>, JsonLdError> {
    let map = match element {
        Value::Null => return Ok(None),
        Value::String(_) | Value::Number(_) | Value::Bool(_) => {
            return Ok(Some(value_object(element, ctx)));
        }
        _ if is_list(element) => {
            let mut out = Vec::new();
            for item in items(element) {
                if let Some(expanded) = expand_element(item, ctx)? {
                    out.push(expanded);
                }
            }
            return Ok(Some(Value::Array(out)));
        }
        Value::Object(map) => map,
        Value::Array(_) => unreachable!("arrays are lists"),
    };

    let owned_ctx;
    let ctx = match map.get("@context") {
        Some(context) => {
            owned_ctx = process_context(context, ctx.clone())?;
            &owned_ctx
        }
        None => ctx,
    };

    if map.contains_key("@value") {
        return Ok(Some(expand_value_object(map, ctx)));
    }

    if let Some(list) = map.get("@list") {
        return expand_element(list, ctx);
    }

    if let Some(set) = map.get("@set") {
        return expand_element(set, ctx);
    }

    let mut node = Map::new();

    if let Some(Value::String(id)) = map.get("@id")
        && !id.is_empty()
    {
        node.insert("@id".into(), Value::String(expand_iri(id, ctx, false)));
    }

    if let Some(types) = map.get("@type").filter(|value| !value.is_null()) {
        let types: Vec<&Value> = match types {
            Value::Array(_) | Value::Object(_) => items(types),
            value => vec![value],
        };
        let expanded: Vec<Value> = types
            .into_iter()
            .filter_map(|kind| kind.as_str().filter(|kind| !kind.is_empty()))
            .map(|kind| Value::String(expand_iri(kind, ctx, true)))
            .collect();

        if !expanded.is_empty() {
            node.insert("@type".into(), Value::Array(expanded));
        }
    }

    if let Some(graph) = map.get("@graph")
        && matches!(graph, Value::Array(_) | Value::Object(_))
    {
        let graph = expand_element(graph, ctx)?;
        node.insert("@graph".into(), Value::Array(as_list(graph)));
    }

    for (key, value) in map {
        if key.is_empty() || is_keyword(key) {
            continue;
        }

        let property = expand_iri(key, ctx, true);
        if property.is_empty() || is_keyword(&property) {
            continue;
        }

        let term_type = ctx.terms.get(key).and_then(|term| term.kind.as_deref());
        let values = expand_property_value(value, ctx, term_type)?;

        if !values.is_empty() {
            node.insert(property, Value::Array(values));
        }
    }

    Ok(Some(Value::Object(node)))
}

fn expand_property_value(value: &Value, ctx: &Context, term_type: Option<&str>) -> Result<Vec<Value>, JsonLdError> {
    if value.is_null() {
        return Ok(Vec::new());
    }

    let list = if is_list(value) { items(value) } else { vec![value] };
    let mut out = Vec::new();

    for item in list {
        if term_type == Some("@id")
            && let Value::String(id) = item
            && !id.is_empty()
        {
            let mut reference = Map::new();
            reference.insert("@id".into(), Value::String(expand_iri(id, ctx, false)));
            out.push(Value::Object(reference));
            continue;
        }

        match expand_element(item, ctx)? {
            None => {}
            Some(Value::Array(entries)) => out.extend(entries),
            Some(expanded) => out.push(expanded),
        }
    }

    Ok(out)
}

fn expand_value_object(element: &Map<String, Value>, ctx: &Context) -> Value {
    let raw = element.get("@value").cloned().unwrap_or(Value::Null);
    let mut value = Map::new();

    if let Some(Value::String(language)) = element.get("@language") {
        value.insert("@value".into(), raw);
        value.insert("@language".into(), Value::String(language.clone()));
    } else {
        let language = ctx
            .language
            .as_ref()
            .filter(|language| !language.is_empty() && raw.is_string());
        value.insert("@value".into(), raw);
        if let Some(language) = language {
            value.insert("@language".into(), Value::String(language.clone()));
        }
    }

    if let Some(Value::String(kind)) = element.get("@type") {
        value.insert("@type".into(), Value::String(expand_iri(kind, ctx, true)));
    }

    Value::Object(value)
}

fn value_object(value: &Value, ctx: &Context) -> Value {
    let mut result = Map::new();
    result.insert("@value".into(), value.clone());

    if value.is_string()
        && let Some(language) = ctx.language.as_ref().filter(|language| !language.is_empty())
    {
        result.insert("@language".into(), Value::String(language.clone()));
    }

    Value::Object(result)
}

fn process_context(context: &Value, mut ctx: Context) -> Result<Context, JsonLdError> {
    match context {
        Value::Null => return Ok(Context::default()),
        Value::String(reference) => {
            let document = DocumentLoader.load_document(reference)?;
            return match document.get("@context") {
                Some(inner) => process_context(inner, ctx),
                None => process_context(&document, ctx),
            };
        }
        Value::Array(_) | Value::Object(_) => {}
        _ => return Err(JsonLdError::Invalid("Invalid JSON-LD context.".into())),
    }

    if is_list(context) {
        for item in items(context) {
            ctx = process_context(item, ctx)?;
        }
        return Ok(ctx);
    }

    let Value::Object(map) = context else {
        unreachable!("lists were handled above");
    };

    if let Some(vocab) = map.get("@vocab") {
        ctx.vocab = match vocab {
            Value::Null => None,
            Value::String(vocab) if vocab.is_empty() => None,
            Value::String(vocab) => Some(vocab.clone()),
            _ => return Err(JsonLdError::Invalid("Invalid JSON-LD @vocab.".into())),
        };
    }

    if let Some(language) = map.get("@language") {
        ctx.language = language.as_str().map(str::to_owned);
    }

    for (term, definition) in map {
        if term.is_empty() || is_keyword(term) {
            continue;
        }

        match definition {
            Value::String(definition) if !definition.is_empty() => {
                let id = expand_iri(definition, &ctx, true);
                ctx.terms.insert(term.clone(), Term { id, kind: None });
            }
            Value::Object(definition) => {
                let id = match definition.get("@id") {
                    Some(Value::String(id)) if !id.is_empty() => id.clone(),
                    Some(_) => continue,
                    None => term.clone(),
                };
                let kind = definition.get("@type").and_then(Value::as_str).map(str::to_owned);
                let id = expand_iri(&id, &ctx, true);
                ctx.terms.insert(term.clone(), Term { id, kind });
            }
            _ => {}
        }
    }

    Ok(ctx)
}

fn expand_iri(value: &str, ctx: &Context, relative_to_vocab: bool) -> String {
    static ABSOLUTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z][a-zA-Z0-9+.-]*://").unwrap());
    static PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-zA-Z][a-zA-Z0-9+.-]*$").unwrap());

    if value.is_empty() || is_keyword(value) {
        return value.to_owned();
    }

    if let Some(term) = ctx.terms.get(value) {
        return term.id.clone();
    }

    if ABSOLUTE.is_match(value) {
        return value.to_owned();
    }

    if let Some((prefix, suffix)) = value.split_once(':') {
        if let Some(term) = ctx.terms.get(prefix)
            && !suffix.starts_with("//")
        {
            return format!("{}{suffix}", term.id);
        }

        if PREFIX.is_match(prefix) {
            return value.to_owned();
        }
    }

    match &ctx.vocab {
        Some(vocab) if relative_to_vocab && !vocab.is_empty() => format!("{vocab}{value}"),
        _ => value.to_owned(),
    }
}

fn walk_nodes(expanded: &Value, nodes: &mut Vec<Map<String, Value>>) {
    if is_list(expanded) {
        for item in items(expanded) {
            walk_nodes(item, nodes);
        }
        return;
    }

    let Value::Object(map) = expanded else {
        return;
    };

    if map.contains_key("@value") {
        return;
    }

    if let Some(graph) = map.get("@graph")
        && matches!(graph, Value::Array(_) | Value::Object(_))
    {
        let has_other_properties = map
            .keys()
            .any(|key| !matches!(key.as_str(), "@graph" | "@id" | "@type"));

        if has_other_properties {
            nodes.push(map.clone());
        }

        walk_nodes(graph, nodes);
        return;
    }

    nodes.push(map.clone());

    for (key, value) in map {
        if key == "@id" || key == "@type" {
            continue;
        }
        walk_nodes(value, nodes);
    }
}

fn as_list(value: Option<Value>) -> Vec<Value> {
    match value {
        None => Vec::new(),
        Some(Value::Array(items)) => items,
        Some(value) => vec![value],
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn schema_org_terms_expand() {
        let nodes = expand(&json!({
            "@context": "https://schema.org",
            "@type": "NewsArticle",
            "headline": "Hola",
            "author": { "@type": "Person", "name": "Óscar" }
        }))
        .unwrap();

        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0]["@type"], json!(["http://schema.org/NewsArticle"]));
        assert_eq!(nodes[0]["http://schema.org/headline"], json!([{ "@value": "Hola" }]));
        assert_eq!(nodes[1]["http://schema.org/name"], json!([{ "@value": "Óscar" }]));
    }

    #[test]
    fn graphs_are_flattened() {
        let nodes = expand(&json!({
            "@context": { "@vocab": "http://schema.org/" },
            "@graph": [{ "@type": "WebPage", "name": "A" }, { "@type": "Person", "name": "B" }]
        }))
        .unwrap();

        assert_eq!(nodes.len(), 2);
    }

    #[test]
    fn remote_contexts_are_refused() {
        assert!(expand(&json!({ "@context": "https://evil.example/ctx", "name": "x" })).is_err());
    }

    #[test]
    fn typed_terms_become_references() {
        let nodes = expand(&json!({
            "@context": { "@vocab": "http://schema.org/", "url": { "@id": "http://schema.org/url", "@type": "@id" } },
            "url": "https://example.com/"
        }))
        .unwrap();

        assert_eq!(
            nodes[0]["http://schema.org/url"],
            json!([{ "@id": "https://example.com/" }])
        );
    }
}
