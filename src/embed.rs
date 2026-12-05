//! The `Embed` service.

use std::time::Duration;

use futures_util::StreamExt;
use serde_json::Value;
use url::Url;

use crate::config::{EmbedConfig, Settings};
use crate::errors::EmbedError;
use crate::extractor_factory::ExtractorFactory;
use crate::http::{Crawler, Transport, UrlPolicy};
use crate::oembed::OEmbed;
use crate::{Adapter, Extractor, Page};

/// Gets the information of web pages, like `Embed\Embed`.
///
/// Build one with [`Embed::new`], change how it sends requests with the builder methods, and
/// call [`get`](Self::get). With the `laravel` feature the
/// [`EmbedServiceProvider`](crate::EmbedServiceProvider) also registers it as a singleton
/// configured from [`EmbedConfig`], and [`embed::get`](crate::get) resolves it.
///
/// ```no_run
/// # async fn example() -> Result<(), embed::EmbedError> {
/// let info = embed::Embed::new()
///     .setting("twitch:parent", "example.com")
///     .get("https://www.youtube.com/watch?v=eiHXASgRTcA")
///     .await?;
///
/// let title = info.title();
/// let code = info.code();
/// # Ok(()) }
/// ```
///
/// To replace the Laravel Rust singleton in `src/app.rs`:
///
/// ```ignore
/// use embed::{Embed, EmbedConfig};
/// use laravel::Application;
///
/// Application::configure()
///     .with_services(|app| {
///         let config = app.config().section::<EmbedConfig>();
///
///         app.instance(Embed::with_config(&config).setting("twitch:parent", "example.com"));
///     });
/// ```
#[derive(Debug, Clone)]
pub struct Embed {
    crawler: Crawler,
    factory: ExtractorFactory,
}

impl Default for Embed {
    fn default() -> Self {
        Self::new()
    }
}

impl Embed {
    /// The service with the default configuration.
    pub fn new() -> Self {
        Self::with_config(&EmbedConfig::default())
    }

    /// The service with this configuration.
    pub fn with_config(config: &EmbedConfig) -> Self {
        Self {
            crawler: Crawler::new(config.clone(), config.url_policy()),
            factory: ExtractorFactory::new(config.settings()),
        }
    }

    /// Set a setting for every extractor, like `setSettings()`.
    ///
    /// ```
    /// let embed = embed::Embed::new()
    ///     .setting("twitch:parent", "example.com")
    ///     .setting("oembed:query_parameters", serde_json::json!({ "maxwidth": 800 }));
    /// ```
    #[must_use]
    pub fn setting(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.factory = self.factory.setting(key, value);
        self
    }

    /// Add these settings to the current ones.
    #[must_use]
    pub fn settings(mut self, settings: Settings) -> Self {
        let merged = self.factory.current_settings().clone().merge(&settings);
        self.factory = self.factory.settings(merged);
        self
    }

    /// Use an adapter for a host and its subdomains.
    #[must_use]
    pub fn adapter(mut self, host: &str, adapter: impl Adapter) -> Self {
        self.factory = self.factory.adapter(host, adapter);
        self
    }

    /// Stop using the adapter of a host.
    #[must_use]
    pub fn without_adapter(mut self, host: &str) -> Self {
        self.factory = self.factory.without_adapter(host);
        self
    }

    /// Use this adapter for hosts without one.
    #[must_use]
    pub fn default_adapter(mut self, adapter: impl Adapter) -> Self {
        self.factory = self.factory.default_adapter(adapter);
        self
    }

    /// Add a detector of your own, read with [`Extractor::get`].
    ///
    /// ```
    /// use serde_json::json;
    ///
    /// let embed = embed::Embed::new().detector("comments", |info| {
    ///     json!(info.document().select("#comments .comment").nodes().len())
    /// });
    /// ```
    #[must_use]
    pub fn detector(mut self, name: &str, detector: impl Fn(&Extractor) -> Value + Send + Sync + 'static) -> Self {
        self.factory = self.factory.detector(name, detector);
        self
    }

    /// Use this policy for every request and redirect.
    #[must_use]
    pub fn url_policy(mut self, policy: UrlPolicy) -> Self {
        self.crawler = self.crawler.with_url_policy(policy);
        self
    }

    /// Send a header with every request, like `addDefaultHeaders()`. A `Referer` is kept on
    /// every redirect, for sites like Vimeo that check it.
    #[must_use]
    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.crawler = self.crawler.header(name, value);
        self
    }

    /// Send the requests through this transport instead of the default one.
    ///
    /// Use it in tests with a [`Fake`](crate::http::Fake), or to send the requests some other
    /// way. A custom transport is never replaced by Laravel's HTTP client.
    #[must_use]
    pub fn transport(mut self, transport: impl Transport) -> Self {
        self.crawler = self.crawler.transport(transport);
        self
    }

    /// How long a request may take, redirects included. Zero means no limit.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.crawler.configure(|config| config.timeout = timeout);
        self
    }

    /// How long to wait for a connection.
    #[must_use]
    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.crawler.configure(|config| config.connect_timeout = timeout);
        self
    }

    /// The `User-Agent` of every request.
    #[must_use]
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.crawler.configure(|config| config.user_agent = user_agent.into());
        self
    }

    /// How many redirects to follow. A negative number means 50.
    #[must_use]
    pub fn max_redirects(mut self, max_redirects: i64) -> Self {
        self.crawler.configure(|config| config.max_redirects = max_redirects);
        self
    }

    /// Whether to follow redirects at all.
    #[must_use]
    pub fn follow_redirects(mut self, follow: bool) -> Self {
        self.crawler.configure(|config| config.follow_redirects = follow);
        self
    }

    /// Whether to verify TLS certificates and host names.
    #[must_use]
    pub fn verify_ssl(mut self, verify: bool) -> Self {
        self.crawler.configure(|config| config.verify_ssl = verify);
        self
    }

    /// The crawler that sends the requests.
    pub fn crawler(&self) -> &Crawler {
        &self.crawler
    }

    /// The factory of extractors.
    pub fn extractor_factory(&self) -> &ExtractorFactory {
        &self.factory
    }

    /// Get the information of a page.
    pub async fn get(&self, url: &str) -> Result<Extractor, EmbedError> {
        let url = self.parse(url)?;
        let response = self.crawler.get(&url).await?;

        self.extract(url, response, true).await
    }

    /// Get the information of several pages at once, in the same order.
    pub async fn get_multi<S: AsRef<str>>(
        &self,
        urls: impl IntoIterator<Item = S>,
    ) -> Result<Vec<Extractor>, EmbedError> {
        let urls = urls
            .into_iter()
            .map(|url| self.parse(url.as_ref()))
            .collect::<Result<Vec<_>, _>>()?;
        let responses = self.crawler.get_many(&urls).await?;

        let extractions = urls
            .into_iter()
            .zip(responses)
            .map(|(url, response)| self.extract(url, response, true))
            .collect::<Vec<_>>();

        futures_util::stream::iter(extractions)
            .buffered(8)
            .collect::<Vec<_>>()
            .await
            .into_iter()
            .collect()
    }

    fn parse(&self, url: &str) -> Result<Url, EmbedError> {
        let parsed = Url::parse(url.trim()).map_err(|_| EmbedError::InvalidUrl(url.to_owned()))?;

        Ok(self.factory.normalize_url(parsed))
    }

    fn extract(
        &self,
        request_uri: Url,
        response: crate::http::Response,
        redirect: bool,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<Extractor, EmbedError>> + Send + '_>> {
        Box::pin(async move {
            let extractor = self.factory.create_extractor(request_uri, response);
            let adapter = self.factory.adapter_for(extractor.uri());

            let oembed = match adapter.oembed_endpoint(&extractor) {
                Some(endpoint) => {
                    let data = OEmbed::fetch(&self.crawler, &endpoint).await;
                    let data = adapter.oembed_data(&extractor, data);
                    OEmbed::new(data, Some(endpoint.url), extractor.uri().clone())
                }
                None => OEmbed::empty(extractor.uri().clone()),
            };

            let extractor = extractor.with_oembed(oembed);
            let page = Page {
                uri: extractor.uri().clone(),
                request_uri: extractor.request_uri().clone(),
                status: extractor.response().status(),
                settings: extractor.settings().clone(),
            };
            let api = adapter.api(&page, &self.crawler).await;
            let extractor = extractor.with_api(api);

            if !redirect || !extractor.oembed().is_empty() {
                return Ok(extractor);
            }

            let Some(target) = extractor.redirect().cloned() else {
                return Ok(extractor);
            };

            match self.crawler.get(&target).await {
                Ok(response) => self.extract(target, response, false).await,
                Err(error) if error.is_blocked() => Ok(extractor),
                Err(error) => Err(error),
            }
        })
    }
}

/// Resolve the `Embed` service registered by the provider.
#[cfg(feature = "laravel")]
pub(crate) async fn service() -> laravel::Result<laravel::container::Inject<Embed>> {
    laravel::resolve::<Embed>().await
}
