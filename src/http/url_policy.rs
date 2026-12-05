//! The rules for which URLs Embed may request, against SSRF.

use std::fmt;
use std::net::IpAddr;
use std::sync::Arc;

use url::{Host, Url};

use super::IpClassifier;
use crate::errors::{BlockReason, EmbedError};

type Resolver = Arc<dyn Fn(&str) -> Vec<String> + Send + Sync>;

/// Which URLs Embed may request, like `Embed\Http\UrlPolicy`.
///
/// By default only `http` and `https` URLs whose host resolves to public addresses pass. The
/// policy runs before every request and every redirect, and the connection is pinned to the
/// addresses it checked, so a second DNS answer can't point it somewhere else.
///
/// ```
/// use embed::UrlPolicy;
///
/// let policy = UrlPolicy::default()
///     .with_allowed_hosts(["intranet.example", "*.internal.example"])
///     .with_allowed_ports([80, 443]);
/// ```
#[derive(Clone, Default)]
pub struct UrlPolicy {
    allow_private: bool,
    allowed_hosts: Vec<String>,
    allowed_ports: Option<Vec<u16>>,
    resolver: Option<Resolver>,
}

impl fmt::Debug for UrlPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UrlPolicy")
            .field("allow_private", &self.allow_private)
            .field("allowed_hosts", &self.allowed_hosts)
            .field("allowed_ports", &self.allowed_ports)
            .field("resolver", &self.resolver.as_ref().map(|_| "custom"))
            .finish()
    }
}

impl UrlPolicy {
    /// Allow hosts that resolve to private, loopback, and reserved addresses.
    #[must_use]
    pub fn allow_private_networks(mut self) -> Self {
        self.allow_private = true;
        self
    }

    /// Allow these hosts or addresses even when they aren't public. `*.example.com` allows
    /// every subdomain of `example.com`, but not `example.com` itself.
    #[must_use]
    pub fn with_allowed_hosts<S: Into<String>>(mut self, hosts: impl IntoIterator<Item = S>) -> Self {
        self.allowed_hosts = hosts.into_iter().map(Into::into).collect();
        self
    }

    /// Only allow these ports. The default port of the scheme counts when the URL has none.
    #[must_use]
    pub fn with_allowed_ports(mut self, ports: impl IntoIterator<Item = u16>) -> Self {
        self.allowed_ports = Some(ports.into_iter().collect());
        self
    }

    /// Resolve hosts with this function instead of DNS, as tests do.
    #[must_use]
    pub fn with_resolver(mut self, resolver: impl Fn(&str) -> Vec<String> + Send + Sync + 'static) -> Self {
        self.resolver = Some(Arc::new(resolver));
        self
    }

    /// Check a URL and return the addresses the request may connect to.
    pub async fn validate(&self, url: &Url) -> Result<Vec<IpAddr>, EmbedError> {
        let blocked = |reason| EmbedError::blocked(url.as_str(), reason);

        if !matches!(url.scheme(), "http" | "https") {
            return Err(blocked(BlockReason::Scheme));
        }

        if url.as_str().contains('\\') || !url.username().is_empty() || url.password().is_some() {
            return Err(blocked(BlockReason::Host));
        }

        let Some(host) = url.host() else {
            return Err(blocked(BlockReason::Host));
        };

        let port = url.port();
        if port == Some(0) {
            return Err(blocked(BlockReason::Port));
        }

        if let Some(allowed) = &self.allowed_ports {
            let effective = url.port_or_known_default().unwrap_or(80);
            if !allowed.contains(&effective) {
                return Err(blocked(BlockReason::Port));
            }
        }

        let (name, ips) = match host {
            Host::Ipv4(ip) => (ip.to_string(), vec![IpAddr::V4(ip)]),
            Host::Ipv6(ip) => (ip.to_string(), vec![IpAddr::V6(ip)]),
            Host::Domain(domain) => {
                let domain = domain.trim_end_matches('.');
                if domain.is_empty()
                    || domain
                        .bytes()
                        .any(|byte| byte <= 0x20 || byte == 0x7f || b"\\@[]".contains(&byte))
                {
                    return Err(blocked(BlockReason::Host));
                }
                (domain.to_owned(), self.resolve(url, domain).await?)
            }
        };

        // One non-public address blocks the whole lookup. An allowlisted address does not
        // exempt the others returned alongside it.
        if !self.allow_private && !self.host_allowed(&name) {
            for ip in &ips {
                if !IpClassifier::is_public_ip(*ip) && !self.host_allowed(&ip.to_string()) {
                    return Err(blocked(BlockReason::NonPublicAddress));
                }
            }
        }

        Ok(ips)
    }

    async fn resolve(&self, url: &Url, host: &str) -> Result<Vec<IpAddr>, EmbedError> {
        let records: Vec<String> = match &self.resolver {
            Some(resolver) => resolver(host),
            None => match tokio::net::lookup_host((host, 0)).await {
                // Like PHP's gethostbynamel(), only IPv4 addresses.
                Ok(addresses) => addresses
                    .filter(|address| address.is_ipv4())
                    .map(|address| address.ip().to_string())
                    .collect(),
                Err(_) => Vec::new(),
            },
        };

        let mut ips: Vec<IpAddr> = Vec::new();

        for record in records {
            let Some(ip) = IpClassifier::parse(&record) else {
                ips.clear();
                break;
            };

            if !ips.contains(&ip) {
                ips.push(ip);
            }
        }

        if ips.is_empty() {
            return Err(EmbedError::network(
                url.as_str(),
                format!("Could not resolve host: {host}"),
            ));
        }

        Ok(ips)
    }

    fn host_allowed(&self, host: &str) -> bool {
        let host = host.to_lowercase();

        self.allowed_hosts.iter().any(|pattern| {
            let pattern = ascii(pattern.trim_end_matches('.'));

            if pattern.is_empty() {
                return false;
            }

            match pattern.strip_prefix('*') {
                Some(suffix) if suffix.starts_with('.') && suffix.len() > 1 => {
                    host.len() > suffix.len() && host.ends_with(suffix)
                }
                _ => host == pattern,
            }
        })
    }
}

/// The ASCII (punycode) form of a host name, so `Bücher.Example` and `xn--bcher-kva.example`
/// are the same host, like PHP's `idn_to_ascii()`.
fn ascii(host: &str) -> String {
    let (wildcard, name) = match host.strip_prefix("*.") {
        Some(name) => ("*.", name),
        None => ("", host),
    };

    match Host::parse(name) {
        Ok(Host::Domain(domain)) => format!("{wildcard}{domain}"),
        _ => host.to_lowercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn public() -> UrlPolicy {
        UrlPolicy::default().with_resolver(|_| vec!["93.184.216.34".to_owned()])
    }

    async fn check(policy: &UrlPolicy, url: &str) -> Result<Vec<IpAddr>, EmbedError> {
        policy.validate(&Url::parse(url).unwrap()).await
    }

    fn reason(result: Result<Vec<IpAddr>, EmbedError>) -> Option<BlockReason> {
        match result {
            Err(EmbedError::Blocked { reason, .. }) => Some(reason),
            _ => None,
        }
    }

    #[laravel::test]
    async fn public_urls_pass() {
        assert!(check(&public(), "https://example.com/page").await.is_ok());
    }

    #[laravel::test]
    async fn private_targets_are_blocked() {
        let policy = public();

        assert_eq!(
            reason(check(&policy, "http://127.0.0.1/").await),
            Some(BlockReason::NonPublicAddress)
        );
        assert_eq!(
            reason(check(&policy, "http://0x7f.1/").await),
            Some(BlockReason::NonPublicAddress)
        );
        assert_eq!(
            reason(check(&policy, "http://[::1]/").await),
            Some(BlockReason::NonPublicAddress)
        );
        assert_eq!(
            reason(check(&policy, "http://169.254.169.254/latest").await),
            Some(BlockReason::NonPublicAddress)
        );
        assert_eq!(
            reason(check(&policy, "ftp://example.com/").await),
            Some(BlockReason::Scheme)
        );
        assert_eq!(
            reason(check(&policy, "http://user:pass@example.com/").await),
            Some(BlockReason::Host)
        );

        let private = UrlPolicy::default().with_resolver(|_| vec!["10.0.0.5".to_owned(), "8.8.8.8".to_owned()]);
        assert_eq!(
            reason(check(&private, "http://mixed.example/").await),
            Some(BlockReason::NonPublicAddress)
        );
    }

    #[laravel::test]
    async fn allowlists_and_ports() {
        let policy = UrlPolicy::default()
            .with_resolver(|_| vec!["192.168.50.202".to_owned()])
            .with_allowed_hosts(["*.casa.example", "amazador.local"])
            .with_allowed_ports([80, 443]);

        assert!(check(&policy, "http://pi.casa.example/").await.is_ok());
        assert!(check(&policy, "http://amazador.local/").await.is_ok());
        assert_eq!(
            reason(check(&policy, "http://casa.example/").await),
            Some(BlockReason::NonPublicAddress)
        );
        assert_eq!(
            reason(check(&policy, "http://amazador.local:8080/").await),
            Some(BlockReason::Port)
        );
        assert!(
            check(&UrlPolicy::default().allow_private_networks(), "http://127.0.0.1/")
                .await
                .is_ok()
        );
    }
}
