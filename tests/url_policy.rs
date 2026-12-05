//! Port of `UrlPolicyTest.php` and `IpClassifierTest.php`.

use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use embed::{BlockReason, EmbedError, IpClassifier, UrlPolicy};
use url::Url;

fn policy(ips: &[&str]) -> UrlPolicy {
    let ips: Vec<String> = ips.iter().map(|ip| (*ip).to_owned()).collect();
    UrlPolicy::default().with_resolver(move |_| ips.clone())
}

/// A policy whose resolver must not run, like the PHP resolver that throws.
fn without_dns() -> UrlPolicy {
    UrlPolicy::default().with_resolver(|host| panic!("DNS was used for {host}"))
}

async fn validate(policy: &UrlPolicy, url: &str) -> Result<Vec<String>, EmbedError> {
    let url = Url::parse(url).unwrap();
    policy
        .validate(&url)
        .await
        .map(|ips| ips.iter().map(IpAddr::to_string).collect())
}

async fn assert_blocked(policy: &UrlPolicy, url: &str, reason: BlockReason) -> EmbedError {
    match validate(policy, url).await {
        Err(error @ EmbedError::Blocked { reason: actual, .. }) if actual == reason => error,
        other => panic!("{url} should be blocked with {reason:?}, got {other:?}"),
    }
}

#[laravel::test]
async fn accepts_a_public_hostname_and_returns_every_address() {
    let ips = validate(&policy(&["8.8.8.8", "1.1.1.1"]), "https://example.com/a")
        .await
        .unwrap();

    assert_eq!(ips, ["8.8.8.8", "1.1.1.1"]);
}

#[laravel::test]
async fn an_underscore_in_the_hostname_is_allowed() {
    let seen = Arc::new(Mutex::new(None));
    let policy = UrlPolicy::default().with_resolver({
        let seen = seen.clone();
        move |host| {
            *seen.lock().unwrap() = Some(host.to_owned());
            vec!["1.1.1.1".to_owned()]
        }
    });

    assert_eq!(
        validate(&policy, "http://my_host.example/path").await.unwrap(),
        ["1.1.1.1"]
    );
    assert_eq!(seen.lock().unwrap().as_deref(), Some("my_host.example"));
}

#[laravel::test]
async fn an_internationalized_name_is_converted_before_the_lookup() {
    let seen = Arc::new(Mutex::new(None));
    let policy = UrlPolicy::default().with_resolver({
        let seen = seen.clone();
        move |host| {
            *seen.lock().unwrap() = Some(host.to_owned());
            vec!["1.1.1.1".to_owned()]
        }
    });

    validate(&policy, "http://bücher.example/").await.unwrap();

    assert_eq!(seen.lock().unwrap().as_deref(), Some("xn--bcher-kva.example"));
}

#[laravel::test]
async fn mixed_public_and_private_addresses_are_blocked() {
    let error = assert_blocked(
        &policy(&["8.8.8.8", "10.0.0.1"]),
        "http://example.com/",
        BlockReason::NonPublicAddress,
    )
    .await;

    assert!(!error.to_string().contains("10.0.0.1"));
    assert!(!error.to_string().contains("8.8.8.8"));
}

#[laravel::test]
async fn a_dns_failure_is_a_network_error() {
    let error = validate(&policy(&[]), "http://missing.test/").await.unwrap_err();

    assert!(matches!(error, EmbedError::Network { .. }), "{error:?}");
    assert!(!error.is_blocked());
}

#[laravel::test]
async fn allowing_private_networks_keeps_the_resolved_addresses() {
    let policy = policy(&["10.1.2.3"]).allow_private_networks();

    assert_eq!(validate(&policy, "http://intranet.test/").await.unwrap(), ["10.1.2.3"]);
}

#[laravel::test]
async fn allowed_hosts_and_wildcards_skip_the_public_address_check() {
    let policy = policy(&["10.0.0.5"]).with_allowed_hosts(["wiki.corp", "*.corp"]);

    assert_eq!(validate(&policy, "http://wiki.corp/a").await.unwrap(), ["10.0.0.5"]);
    assert_eq!(validate(&policy, "http://a.b.corp/a").await.unwrap(), ["10.0.0.5"]);
    assert_blocked(&policy, "http://corp/a", BlockReason::NonPublicAddress).await;
    assert_blocked(&policy, "http://evil.com/", BlockReason::NonPublicAddress).await;
}

#[laravel::test]
async fn one_allowed_address_does_not_exempt_another() {
    let mixed = policy(&["8.8.8.8", "10.0.0.1"]).with_allowed_hosts(["8.8.8.8"]);
    assert_blocked(&mixed, "http://evil.example/", BlockReason::NonPublicAddress).await;

    let only = policy(&["10.0.0.1"]).with_allowed_hosts(["10.0.0.1"]);
    assert_eq!(validate(&only, "http://evil.example/").await.unwrap(), ["10.0.0.1"]);
}

#[laravel::test]
async fn an_allowed_host_matches_the_unicode_name_and_its_punycode() {
    let unicode = policy(&["10.0.0.8"]).with_allowed_hosts(["Bücher.Example"]);
    assert_eq!(
        validate(&unicode, "http://bücher.example/").await.unwrap(),
        ["10.0.0.8"]
    );

    let punycode = policy(&["10.0.0.8"]).with_allowed_hosts(["xn--bcher-kva.example"]);
    assert_eq!(
        validate(&punycode, "http://bücher.example/").await.unwrap(),
        ["10.0.0.8"]
    );
}

#[laravel::test]
async fn allowed_ports_use_the_scheme_default() {
    let policy = policy(&["1.1.1.1"]).with_allowed_ports([80, 443]);

    assert_eq!(validate(&policy, "http://example.com/").await.unwrap(), ["1.1.1.1"]);
    assert_eq!(validate(&policy, "https://example.com/").await.unwrap(), ["1.1.1.1"]);
    assert_blocked(&policy, "http://example.com:8080/", BlockReason::Port).await;
    assert_eq!(validate(&policy, "http://example.com:443/").await.unwrap(), ["1.1.1.1"]);
}

#[laravel::test]
async fn literal_loopback_spellings_are_blocked_without_dns() {
    let policy = without_dns();

    for url in [
        "http://127.0.0.1/",
        "http://2130706433/",
        "http://127.1/",
        "http://0177.0.0.1/",
        "http://0x7f000001/",
        "http://0x7f.0.0.1/",
        "http://[::1]/",
        "http://[::ffff:127.0.0.1]/",
        "http://[::ffff:7f00:1]/",
        "http://[64:ff9b::7f00:1]/",
        "http://[64:ff9b::127.0.0.1]/",
        "http://[2002:7f00:1::]/",
        "http://169.254.169.254/",
    ] {
        assert_blocked(&policy, url, BlockReason::NonPublicAddress).await;
    }
}

#[laravel::test]
async fn a_public_numeric_literal_does_not_use_dns() {
    let policy = without_dns();

    assert_eq!(validate(&policy, "http://134744072/path").await.unwrap(), ["8.8.8.8"]);
    assert_eq!(
        validate(&policy, "http://[::ffff:8.8.8.8]/").await.unwrap(),
        ["::ffff:8.8.8.8"]
    );
}

#[laravel::test]
async fn rejected_urls() {
    for (url, reason) in [
        ("ftp://example.com/", BlockReason::Scheme),
        ("file:///etc/passwd", BlockReason::Scheme),
        ("gopher://127.0.0.1/", BlockReason::Scheme),
        ("http://user:pass@example.com/", BlockReason::Host),
    ] {
        assert_blocked(&policy(&["8.8.8.8"]), url, reason).await;
    }

    // Relative URLs, an empty host, or a space in the host are not URLs: `Url::parse` rejects
    // them before the policy, as the PSR-7 factory does in PHP.
    for url in ["/x", "//example.com/x", "http://", "http://ex ample.com/"] {
        assert!(Url::parse(url).is_err(), "{url}");
    }

    // WHATWG parsing reads `\` as `/`, so this URL asks example.com, not 127.0.0.1.
    let url = Url::parse("http://example.com\\@127.0.0.1/").unwrap();
    assert_eq!(url.host_str(), Some("example.com"));
}

#[laravel::test]
async fn the_blocked_error_carries_the_url_and_the_reason() {
    let error = validate(&UrlPolicy::default(), "http://127.0.0.1/secret")
        .await
        .unwrap_err();

    match error {
        EmbedError::Blocked { reason, url, .. } => {
            assert_eq!(reason, BlockReason::NonPublicAddress);
            assert_eq!(reason.as_str(), "non_public_address");
            assert_eq!(url, "http://127.0.0.1/secret");
        }
        other => panic!("{other:?}"),
    }
}

#[laravel::test]
async fn builders_do_not_change_the_original_policy() {
    let policy = UrlPolicy::default();
    let relaxed = policy.clone().allow_private_networks();

    assert_blocked(&policy, "http://10.0.0.1/", BlockReason::NonPublicAddress).await;
    assert_eq!(validate(&relaxed, "http://10.0.0.1/").await.unwrap(), ["10.0.0.1"]);
}

#[laravel::test]
async fn ip_classifier_knows_public_addresses() {
    for (ip, public) in [
        ("0.0.0.0", false),
        ("0.255.255.255", false),
        ("10.0.0.0", false),
        ("10.255.255.255", false),
        ("11.0.0.1", true),
        ("100.64.0.0", false),
        ("100.127.255.255", false),
        ("100.63.255.255", true),
        ("100.128.0.0", true),
        ("127.0.0.1", false),
        ("127.255.255.255", false),
        ("169.254.0.0", false),
        ("169.254.169.254", false),
        ("172.15.255.255", true),
        ("172.16.0.0", false),
        ("172.31.255.255", false),
        ("172.32.0.0", true),
        ("192.0.0.0", false),
        ("192.0.0.255", false),
        ("192.0.1.1", true),
        ("192.0.2.1", false),
        ("192.88.99.1", false),
        ("192.168.1.1", false),
        ("198.18.0.1", false),
        ("198.19.255.255", false),
        ("198.17.255.255", true),
        ("198.20.0.1", true),
        ("198.51.100.1", false),
        ("203.0.113.1", false),
        ("223.255.255.255", true),
        ("224.0.0.1", false),
        ("239.255.255.255", false),
        ("240.0.0.1", false),
        ("255.255.255.255", false),
        ("8.8.8.8", true),
        ("1.1.1.1", true),
        ("::", false),
        ("::1", false),
        ("fc00::1", false),
        ("fd12:3456:789a::1", false),
        ("fe80::1", false),
        ("febf::1", false),
        ("fec0::1", false),
        ("ff02::1", false),
        ("2001:db8::1", false),
        ("100::", false),
        ("100::1", false),
        ("2001:0:4136:e378::1", false),
        ("64:ff9b:1::1", false),
        ("2001:4860:4860::8888", true),
        ("2606:4700:4700::1111", true),
        ("100:0:0:1::", true),
        ("::ffff:8.8.8.8", true),
        ("::ffff:808:808", true),
        ("::ffff:127.0.0.1", false),
        ("::ffff:7f00:1", false),
        ("::8.8.8.8", true),
        ("::7f00:1", false),
        ("64:ff9b::8.8.8.8", true),
        ("64:ff9b::127.0.0.1", false),
        ("64:ff9b::7f00:1", false),
        ("2002:808:808::", true),
        ("2002:7f00:1::", false),
        ("2002:c0a8:1::", false),
        ("2130706433", false),
        ("127.1", false),
        ("0177.0.0.1", false),
        ("0x7f000001", false),
        ("0x7f.0.0.1", false),
        ("134744072", true),
        ("example.com", false),
        ("", false),
        ("8.8.8.8.8", false),
    ] {
        assert_eq!(IpClassifier::is_public(ip), public, "{ip}");
    }
}

#[laravel::test]
async fn ip_classifier_normalizes_alternative_spellings() {
    assert_eq!(IpClassifier::canonical("2130706433").as_deref(), Some("127.0.0.1"));
    assert_eq!(IpClassifier::canonical("127.1").as_deref(), Some("127.0.0.1"));
    assert_eq!(IpClassifier::canonical("0177.0.0.1").as_deref(), Some("127.0.0.1"));
    assert_eq!(IpClassifier::canonical("0x7f000001").as_deref(), Some("127.0.0.1"));
    assert_eq!(IpClassifier::canonical("134744072").as_deref(), Some("8.8.8.8"));
    assert_eq!(IpClassifier::canonical("8.8.8.8").as_deref(), Some("8.8.8.8"));
    assert_eq!(IpClassifier::canonical("example.com"), None);
    assert_eq!(IpClassifier::canonical("0x7f.example.com"), None);
}

#[laravel::test]
async fn ip_classifier_treats_ipv4_mapped_as_the_same_address() {
    assert!(IpClassifier::equals("127.0.0.1", "::ffff:127.0.0.1"));
    assert!(IpClassifier::equals("8.8.8.8", "::ffff:808:808"));
    assert!(!IpClassifier::equals("8.8.8.8", "1.1.1.1"));
    assert!(!IpClassifier::equals("8.8.8.8", "2002:808:808::"));
}
