use serde_json::Value;
use url::Url;

use super::JsonLdError;

/// The schema.org context bundled with the package.
pub const SCHEMA_CONTEXT: &str = r#"{"@context":{"@vocab":"http://schema.org/"}}"#;

const SCHEMA_HOSTS: [&str; 3] = ["schema.org", "www.schema.org", "schema.googleapis.com"];

/// Loads `@context` documents without touching the network, like `Embed\JsonLd\DocumentLoader`.
#[derive(Debug, Default, Clone, Copy)]
pub struct DocumentLoader;

impl DocumentLoader {
    /// The document for a context reference: inline JSON, or the bundled schema.org context.
    pub fn load_document(&self, url: &str) -> Result<Value, JsonLdError> {
        let trimmed = url.trim();

        if trimmed.starts_with('{') || trimmed.starts_with('[') {
            return serde_json::from_str(trimmed)
                .map_err(|error| JsonLdError::Invalid(format!("Invalid JSON-LD document: {error}")));
        }

        if is_schema_org_context(trimmed) {
            return Ok(serde_json::from_str(SCHEMA_CONTEXT).expect("the bundled context is valid JSON"));
        }

        Err(JsonLdError::RemoteContext)
    }
}

fn is_schema_org_context(url: &str) -> bool {
    let Ok(parsed) = Url::parse(url) else {
        return false;
    };

    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }

    // `Url` drops the default port, so any port left is not the default one.
    if parsed.port().is_some() {
        return false;
    }

    let Some(host) = parsed.host_str() else {
        return false;
    };

    if !SCHEMA_HOSTS.contains(&host.to_lowercase().as_str()) {
        return false;
    }

    is_schema_context_path(parsed.path())
}

fn is_schema_context_path(path: &str) -> bool {
    let normalized = path.trim_end_matches('/').to_lowercase();

    if is_bundled_context_path(&normalized) {
        return true;
    }

    match normalized.strip_suffix(".jsonld") {
        Some(without) => is_bundled_context_path(without.trim_end_matches('/')),
        None => false,
    }
}

fn is_bundled_context_path(path: &str) -> bool {
    matches!(path, "" | "/docs/jsonldcontext.json" | "/docs/jsonldcontext.jsonld")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_org_contexts_are_bundled() {
        let loader = DocumentLoader;

        for url in [
            "https://schema.org",
            "http://schema.org/",
            "https://www.schema.org/docs/jsonldcontext.json",
            "https://schema.org/docs/jsonldcontext.jsonld",
        ] {
            assert!(loader.load_document(url).is_ok(), "{url}");
        }

        for url in [
            "https://example.com/context.jsonld",
            "https://schema.org.jsonld",
            "https://schema.org:8443/",
            "https://user@schema.org/",
            "file:///etc/passwd",
            "https://schema.org/Person",
        ] {
            assert!(
                matches!(loader.load_document(url), Err(JsonLdError::RemoteContext)),
                "{url}"
            );
        }
    }
}
