//! Embed's configuration and the settings adapters read.

use std::time::Duration;

use serde_json::{Map, Value};

use crate::http::UrlPolicy;

/// How Embed sends its requests, plus the tokens some adapters need.
///
/// On its own, build it with [`EmbedConfig::default()`] and change its fields, or use the
/// builder methods of [`Embed`](crate::Embed). With the `laravel` feature it is also the
/// `embed` configuration section, read from these variables, all optional. An application may
/// change it in its `src/app.rs` with `config.section_mut::<EmbedConfig>()`.
///
/// | Variable | Default | PHP setting |
/// | --- | --- | --- |
/// | `EMBED_USER_AGENT` | Firefox 73 on macOS | `user_agent` |
/// | `EMBED_TIMEOUT` | 10 seconds | `timeout` |
/// | `EMBED_CONNECT_TIMEOUT` | 10 seconds | `connect_timeout` |
/// | `EMBED_MAX_REDIRECTS` | 10 (negative is 50) | `max_redirs` |
/// | `EMBED_FOLLOW_REDIRECTS` | `true` | `follow_location` |
/// | `EMBED_VERIFY_SSL` | `true` | `ssl_verify_host`, `ssl_verify_peer` |
/// | `EMBED_ALLOW_PRIVATE_NETWORKS` | `false` | `UrlPolicy::allowPrivateNetworks()` |
/// | `EMBED_ALLOWED_HOSTS` | none, comma separated | `UrlPolicy::withAllowedHosts()` |
/// | `EMBED_ALLOWED_PORTS` | any, comma separated | `UrlPolicy::withAllowedPorts()` |
/// | `EMBED_FACEBOOK_TOKEN` | none | `facebook:token` |
/// | `EMBED_INSTAGRAM_TOKEN` | none | `instagram:token` |
/// | `EMBED_TWITTER_TOKEN` | none | `twitter:token` |
/// | `EMBED_TWITCH_PARENT` | none | `twitch:parent` |
/// | `EMBED_MASTODON_IFRAME` | `false` | `mastodon:iframe` |
#[derive(Debug, Clone)]
#[cfg_attr(feature = "laravel", derive(laravel::config::Section))]
pub struct EmbedConfig {
    /// The `User-Agent` of every request.
    #[cfg_attr(
        feature = "laravel",
        env(
            "EMBED_USER_AGENT",
            default = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:73.0) Gecko/20100101 Firefox/73.0"
        )
    )]
    pub user_agent: String,

    /// How long a request may take, redirects included. Zero means no limit.
    #[cfg_attr(feature = "laravel", env("EMBED_TIMEOUT", seconds, default = 10))]
    pub timeout: Duration,

    /// How long to wait for a connection.
    #[cfg_attr(feature = "laravel", env("EMBED_CONNECT_TIMEOUT", seconds, default = 10))]
    pub connect_timeout: Duration,

    /// How many redirects to follow. A negative number means 50.
    #[cfg_attr(feature = "laravel", env("EMBED_MAX_REDIRECTS", default = 10))]
    pub max_redirects: i64,

    /// Whether to follow redirects at all.
    #[cfg_attr(feature = "laravel", env("EMBED_FOLLOW_REDIRECTS", default = true))]
    pub follow_redirects: bool,

    /// Whether to verify TLS certificates and host names.
    #[cfg_attr(feature = "laravel", env("EMBED_VERIFY_SSL", default = true))]
    pub verify_ssl: bool,

    /// Allow hosts that resolve to private networks. Never in production with user URLs.
    #[cfg_attr(feature = "laravel", env("EMBED_ALLOW_PRIVATE_NETWORKS", default = false))]
    pub allow_private_networks: bool,

    /// Hosts allowed even when they resolve to private networks, such as `*.internal.example`.
    #[cfg_attr(feature = "laravel", env("EMBED_ALLOWED_HOSTS", separator = ","))]
    pub allowed_hosts: Vec<String>,

    /// The only ports allowed, when not empty.
    #[cfg_attr(feature = "laravel", env("EMBED_ALLOWED_PORTS", separator = ","))]
    pub allowed_ports: Vec<String>,

    /// The Facebook app token for the oEmbed API.
    #[cfg_attr(feature = "laravel", env("EMBED_FACEBOOK_TOKEN"))]
    pub facebook_token: Option<String>,

    /// The Facebook app token for Instagram's oEmbed API.
    #[cfg_attr(feature = "laravel", env("EMBED_INSTAGRAM_TOKEN"))]
    pub instagram_token: Option<String>,

    /// The bearer token for Twitter's API.
    #[cfg_attr(feature = "laravel", env("EMBED_TWITTER_TOKEN"))]
    pub twitter_token: Option<String>,

    /// The domain that embeds Twitch players.
    #[cfg_attr(feature = "laravel", env("EMBED_TWITCH_PARENT"))]
    pub twitch_parent: Option<String>,

    /// Embed Mastodon posts as `<iframe>` instead of their oEmbed code.
    #[cfg_attr(feature = "laravel", env("EMBED_MASTODON_IFRAME", default = false))]
    pub mastodon_iframe: bool,
}

#[cfg(not(feature = "laravel"))]
impl Default for EmbedConfig {
    fn default() -> Self {
        Self {
            user_agent: DEFAULT_USER_AGENT.to_owned(),
            timeout: Duration::from_secs(10),
            connect_timeout: Duration::from_secs(10),
            max_redirects: 10,
            follow_redirects: true,
            verify_ssl: true,
            allow_private_networks: false,
            allowed_hosts: Vec::new(),
            allowed_ports: Vec::new(),
            facebook_token: None,
            instagram_token: None,
            twitter_token: None,
            twitch_parent: None,
            mastodon_iframe: false,
        }
    }
}

/// The `User-Agent` of the PHP version: Firefox 73 on macOS.
#[cfg(not(feature = "laravel"))]
const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:73.0) Gecko/20100101 Firefox/73.0";

impl EmbedConfig {
    /// The [`UrlPolicy`] these settings describe.
    pub fn url_policy(&self) -> UrlPolicy {
        let mut policy = UrlPolicy::default().with_allowed_hosts(
            self.allowed_hosts
                .iter()
                .filter(|host| !host.trim().is_empty())
                .map(|host| host.trim().to_owned()),
        );

        if self.allow_private_networks {
            policy = policy.allow_private_networks();
        }

        let ports: Vec<u16> = self
            .allowed_ports
            .iter()
            .filter_map(|port| port.trim().parse().ok())
            .collect();
        if !ports.is_empty() {
            policy = policy.with_allowed_ports(ports);
        }

        policy
    }

    /// The extractor settings these values describe, with the keys of the PHP version.
    pub fn settings(&self) -> Settings {
        let mut settings = Settings::default();

        let tokens = [
            ("facebook:token", &self.facebook_token),
            ("instagram:token", &self.instagram_token),
            ("twitter:token", &self.twitter_token),
            ("twitch:parent", &self.twitch_parent),
        ];

        for (key, value) in tokens {
            if let Some(value) = value.as_deref().filter(|value| !value.is_empty()) {
                settings = settings.set(key, value);
            }
        }

        if self.mastodon_iframe {
            settings = settings.set("mastodon:iframe", true);
        }

        settings
    }
}

/// The settings adapters and detectors read, like PHP's `Embed::setSettings()`.
///
/// Keys keep the PHP names: `twitch:parent`, `oembed:query_parameters`, `facebook:token`,
/// `instagram:token`, `twitter:token`, and `mastodon:iframe`. Custom adapters may read keys
/// of their own.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settings(Map<String, Value>);

impl Settings {
    /// Set a value, replacing the old one.
    #[must_use]
    pub fn set(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.0.insert(key.to_owned(), value.into());
        self
    }

    /// Add these settings, replacing the ones with the same key.
    #[must_use]
    pub fn merge(mut self, other: &Settings) -> Self {
        for (key, value) in &other.0 {
            self.0.insert(key.clone(), value.clone());
        }
        self
    }

    /// A value, or `None` when it isn't set.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }

    /// A text value, or `None` when it isn't set or isn't text.
    pub fn str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Value::as_str)
    }

    /// Whether a value is exactly `true`, as `getSetting(..) === true` checks.
    pub fn is_true(&self, key: &str) -> bool {
        self.get(key) == Some(&Value::Bool(true))
    }

    /// Every setting.
    pub fn all(&self) -> &Map<String, Value> {
        &self.0
    }
}
