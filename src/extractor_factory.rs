//! Picks the adapter of each site, like `Embed\ExtractorFactory`.

use std::sync::Arc;

use indexmap::IndexMap;
use serde_json::Value;
use url::Url;

use crate::adapter::DefaultAdapter;
use crate::config::Settings;
use crate::extractor::Detector;
use crate::http::Response;
use crate::{Adapter, Extractor, adapters};

/// The adapters by host, the detectors of your own, and the settings of every extractor.
#[derive(Clone)]
pub struct ExtractorFactory {
    adapters: Vec<(String, Arc<dyn Adapter>)>,
    default: Arc<dyn Adapter>,
    detectors: IndexMap<String, Detector>,
    settings: Settings,
}

impl std::fmt::Debug for ExtractorFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExtractorFactory")
            .field(
                "adapters",
                &self.adapters.iter().map(|(host, _)| host).collect::<Vec<_>>(),
            )
            .field("detectors", &self.detectors.keys().collect::<Vec<_>>())
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

impl Default for ExtractorFactory {
    fn default() -> Self {
        Self::new(Settings::default())
    }
}

impl ExtractorFactory {
    /// The bundled adapters, with these settings.
    pub fn new(settings: Settings) -> Self {
        Self {
            adapters: adapters::defaults(),
            default: Arc::new(DefaultAdapter),
            detectors: IndexMap::new(),
            settings,
        }
    }

    /// Use an adapter for a host and its subdomains, like `addAdapter()`. It replaces the
    /// adapter of the same host, or goes after the bundled ones.
    #[must_use]
    pub fn adapter(mut self, host: &str, adapter: impl Adapter) -> Self {
        let adapter: Arc<dyn Adapter> = Arc::new(adapter);

        match self.adapters.iter_mut().find(|(existing, _)| existing == host) {
            Some(entry) => entry.1 = adapter,
            None => self.adapters.push((host.to_owned(), adapter)),
        }

        self
    }

    /// Stop using the adapter of a host, like `removeAdapter()`.
    #[must_use]
    pub fn without_adapter(mut self, host: &str) -> Self {
        self.adapters.retain(|(existing, _)| existing != host);
        self
    }

    /// The adapter for hosts without one, like `setDefault()`.
    #[must_use]
    pub fn default_adapter(mut self, adapter: impl Adapter) -> Self {
        self.default = Arc::new(adapter);
        self
    }

    /// Add a detector of your own to every extractor, like `addDetector()`.
    #[must_use]
    pub fn detector(mut self, name: &str, detector: impl Fn(&Extractor) -> Value + Send + Sync + 'static) -> Self {
        let name = name
            .chars()
            .flat_map(|character| {
                if character.is_ascii_uppercase() {
                    vec!['_', character.to_ascii_lowercase()]
                } else {
                    vec![character]
                }
            })
            .collect();

        self.detectors.insert(name, Arc::new(detector));
        self
    }

    /// Set a setting, like a key of `setSettings()`.
    #[must_use]
    pub fn setting(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.settings = self.settings.set(key, value);
        self
    }

    /// Replace every setting, like `setSettings()`.
    #[must_use]
    pub fn settings(mut self, settings: Settings) -> Self {
        self.settings = settings;
        self
    }

    /// The current settings.
    pub fn current_settings(&self) -> &Settings {
        &self.settings
    }

    /// The adapter of a URL's host: the first one whose host is the URL's, or a parent
    /// domain of it.
    pub fn adapter_for(&self, url: &Url) -> Arc<dyn Adapter> {
        let host = url.host_str().unwrap_or_default();

        self.adapters
            .iter()
            .find(|(adapter_host, _)| {
                host == adapter_host
                    || (host.len() > adapter_host.len()
                        && host.ends_with(adapter_host.as_str())
                        && host.as_bytes()[host.len() - adapter_host.len() - 1] == b'.')
            })
            .map(|(_, adapter)| adapter.clone())
            .unwrap_or_else(|| self.default.clone())
    }

    /// Let the URL's adapter rewrite it before it's requested, like `normalizeUri()`.
    pub fn normalize_url(&self, url: Url) -> Url {
        self.adapter_for(&url).normalize_url(url)
    }

    /// The extractor of a response, without the oEmbed data and the API yet.
    pub fn create_extractor(&self, request_uri: Url, response: Response) -> Extractor {
        let adapter = self.adapter_for(response.url());

        Extractor::new(request_uri, response, adapter, self.settings.clone()).with_detectors(&self.detectors)
    }
}
