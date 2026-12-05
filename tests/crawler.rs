//! Port of `CurlClientTest.php`: the crawler against a real HTTP server on `127.0.0.1`. The
//! names `allowed.test` and `other.test` resolve to it through the policy, so every request
//! also proves the connection is pinned to the checked address.

mod common;
#[path = "common/server.rs"]
mod server;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use embed::{BlockReason, Crawler, EmbedConfig, EmbedError, UrlPolicy};
use laravel::testing::prelude::*;
use server::LocalServer;
use url::Url;

fn policy() -> UrlPolicy {
    UrlPolicy::default()
        .with_allowed_hosts(["allowed.test", "other.test"])
        .with_resolver(|host| match host {
            "allowed.test" | "other.test" => vec!["127.0.0.1".to_owned()],
            "internal.test" => vec!["10.0.0.1".to_owned()],
            _ => Vec::new(),
        })
}

fn config() -> EmbedConfig {
    EmbedConfig {
        timeout: Duration::from_secs(3).into(),
        connect_timeout: Duration::from_secs(3).into(),
        ..EmbedConfig::default()
    }
}

fn crawler() -> Crawler {
    Crawler::new(config(), policy())
}

async fn get(crawler: &Crawler, url: &str) -> Result<embed::Response, EmbedError> {
    crawler.get(&Url::parse(url).unwrap()).await
}

fn reason(error: &EmbedError) -> Option<BlockReason> {
    match error {
        EmbedError::Blocked { reason, .. } => Some(*reason),
        _ => None,
    }
}

fn encode(value: &str) -> String {
    embed::support::rawurlencode(value)
}

#[laravel::test(app = common::create)]
async fn an_internationalized_host_is_pinned_in_punycode(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;
    let seen = Arc::new(std::sync::Mutex::new(String::new()));
    let policy = UrlPolicy::default()
        .with_allowed_hosts(["bücher.example"])
        .with_resolver({
            let seen = seen.clone();
            move |host| {
                *seen.lock().unwrap() = host.to_owned();
                vec!["127.0.0.1".to_owned()]
            }
        });

    let response = get(
        &Crawler::new(config(), policy),
        &format!("http://bücher.example:{}/landed", server.port()),
    )
    .await
    .unwrap();

    assert_eq!(response.status(), 200);
    assert_eq!(*seen.lock().unwrap(), "xn--bcher-kva.example");
    assert_eq!(server.paths(), ["/landed"]);
}

#[laravel::test(app = common::create)]
async fn a_pinned_host_reaches_the_local_server(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;

    let response = get(&crawler(), &server.url("/landed")).await.unwrap();

    assert_eq!(response.status(), 200);
    assert_eq!(response.text(), "ok");
    assert_eq!(response.url().as_str(), server.url("/landed"));
    assert_eq!(server.paths(), ["/landed"]);
}

#[laravel::test(app = common::create)]
async fn a_redirect_to_loopback_is_blocked_before_it_is_requested(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;
    let target = format!("http://127.0.0.1:{}/secret", server.port());

    for status in [301, 302, 303, 307, 308] {
        server.clear();

        let error = get(
            &crawler(),
            &server.url(&format!("/go?code={status}&to={}", encode(&target))),
        )
        .await
        .unwrap_err();

        assert_eq!(reason(&error), Some(BlockReason::NonPublicAddress), "{status}");
        assert!(!error.to_string().contains("127.0.0.1"), "{error}");
        assert_eq!(server.paths(), ["/go"]);
    }
}

#[laravel::test(app = common::create)]
async fn a_redirect_to_a_private_name_is_blocked_without_leaking_the_address(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;
    let target = format!("http://internal.test:{}/secret", server.port());

    let error = get(&crawler(), &server.url(&format!("/go?code=302&to={}", encode(&target))))
        .await
        .unwrap_err();

    assert_eq!(reason(&error), Some(BlockReason::NonPublicAddress));
    assert!(!error.to_string().contains("10.0.0.1"));
    assert_eq!(server.paths(), ["/go"]);
}

#[laravel::test(app = common::create)]
async fn a_relative_redirect_keeps_the_base_port(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;

    let response = get(
        &crawler(),
        &server.url(&format!("/go?code=302&to={}", encode("/landed"))),
    )
    .await
    .unwrap();

    assert_eq!(response.status(), 200);
    assert_eq!(response.url().as_str(), server.url("/landed"));
    assert_eq!(server.paths(), ["/go", "/landed"]);
}

#[laravel::test(app = common::create)]
async fn a_protocol_relative_loopback_is_blocked(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;

    let error = get(
        &crawler(),
        &server.url(&format!("/go?code=302&to={}", encode("//127.0.0.1/secret"))),
    )
    .await
    .unwrap_err();

    assert!(error.is_blocked());
    assert_eq!(server.paths(), ["/go"]);
}

#[laravel::test(app = common::create)]
async fn a_redirect_to_a_forbidden_scheme_is_blocked(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;

    for target in ["file:///etc/passwd", "gopher://127.0.0.1/secret"] {
        server.clear();

        let error = get(&crawler(), &server.url(&format!("/go?code=302&to={}", encode(target))))
            .await
            .unwrap_err();

        assert_eq!(reason(&error), Some(BlockReason::Scheme), "{target}");
        assert_eq!(server.paths(), ["/go"]);
    }
}

#[laravel::test(app = common::create)]
async fn an_unparsable_redirect_is_blocked(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;

    let error = get(
        &crawler(),
        &server.url(&format!("/go?code=302&to={}", encode("http://"))),
    )
    .await
    .unwrap_err();

    assert_eq!(reason(&error), Some(BlockReason::Redirect));
    assert_eq!(server.paths(), ["/go"]);
}

#[laravel::test(app = common::create)]
async fn a_three_hop_chain_uses_the_final_url(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;

    let response = get(&crawler(), &server.url("/chain?i=0&n=3")).await.unwrap();

    assert_eq!(response.status(), 200);
    assert_eq!(response.text(), "done");
    assert_eq!(response.url().as_str(), server.url("/chain?i=3&n=3"));
    assert_eq!(server.paths(), ["/chain", "/chain", "/chain", "/chain"]);
    assert_eq!(server.queries(), ["i=0&n=3", "i=1&n=3", "i=2&n=3", "i=3&n=3"]);
}

#[laravel::test(app = common::create)]
async fn too_many_redirects_fail(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;

    let error = get(&crawler(), &server.url("/chain?i=0&n=11")).await.unwrap_err();

    assert!(
        matches!(&error, EmbedError::Network { message, .. } if message == "Number of redirects hit maximum amount"),
        "{error:?}"
    );
    let queries = server.queries();
    assert!(!queries.contains(&"i=11&n=11".to_owned()));
    assert!(queries.contains(&"i=10&n=11".to_owned()));
    assert_eq!(queries.len(), 11);
}

#[laravel::test(app = common::create)]
async fn negative_max_redirects_follow_up_to_the_cap(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;
    let crawler = Crawler::new(
        EmbedConfig {
            max_redirects: -1,
            ..config()
        },
        policy(),
    );

    assert_eq!(
        get(&crawler, &server.url("/chain?i=0&n=3")).await.unwrap().status(),
        200
    );
    assert_eq!(server.paths(), ["/chain", "/chain", "/chain", "/chain"]);

    server.clear();
    let error = get(&crawler, &server.url("/chain?i=0&n=51")).await.unwrap_err();

    assert!(matches!(error, EmbedError::Network { .. }));
    let queries = server.queries();
    assert!(queries.contains(&"i=50&n=51".to_owned()));
    assert!(!queries.contains(&"i=51&n=51".to_owned()));
    assert_eq!(queries.len(), 51);
}

#[laravel::test(app = common::create)]
async fn the_timeout_is_a_budget_across_redirects(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;
    let next = encode("/pause?ms=700");

    let short = Crawler::new(
        EmbedConfig {
            timeout: Duration::from_secs(1).into(),
            ..config()
        },
        policy(),
    );
    let error = get(&short, &server.url(&format!("/pause?ms=700&to={next}")))
        .await
        .unwrap_err();
    assert!(matches!(error, EmbedError::Network { .. }), "{error:?}");

    let long = Crawler::new(
        EmbedConfig {
            timeout: Duration::from_secs(2).into(),
            ..config()
        },
        policy(),
    );
    assert_eq!(get(&long, &server.url("/pause?ms=300")).await.unwrap().status(), 200);
}

#[laravel::test(app = common::create)]
async fn not_following_redirects_returns_the_redirect(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;
    let crawler = Crawler::new(
        EmbedConfig {
            follow_redirects: false,
            ..config()
        },
        policy(),
    );

    let response = get(&crawler, &server.url(&format!("/go?code=302&to={}", encode("/landed"))))
        .await
        .unwrap();

    assert_eq!(response.status(), 302);
    assert_eq!(server.paths(), ["/go"]);
}

#[laravel::test(app = common::create)]
async fn the_cookie_of_a_redirect_is_sent_on_the_next_hop(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;

    assert_eq!(get(&crawler(), &server.url("/set-cookie")).await.unwrap().status(), 200);

    let rows = server.requests();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].path, "/read-cookie");
    assert!(rows[1].cookie.contains("consent=yes"));
}

#[laravel::test(app = common::create)]
async fn an_explicit_referer_is_kept_across_redirects(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;
    let crawler = crawler().header("Referer", "https://www.example.com/");

    assert_eq!(
        get(&crawler, &server.url(&format!("/go?code=302&to={}", encode("/landed"))))
            .await
            .unwrap()
            .status(),
        200
    );

    let rows = server.requests();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].referer, "https://www.example.com/");
    assert_eq!(rows[1].referer, "https://www.example.com/");
}

#[laravel::test(app = common::create)]
async fn the_referer_is_the_previous_url_when_none_is_set(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;
    let start = server.url(&format!("/go?code=302&to={}", encode("/landed")));

    assert_eq!(get(&crawler(), &start).await.unwrap().status(), 200);

    let rows = server.requests();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].referer, "");
    assert_eq!(rows[1].referer, start);
}

#[laravel::test(app = common::create)]
async fn authorization_and_cookie_are_stripped_when_the_host_changes(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;
    let url = Url::parse(&server.url(&format!("/to-other?port={}", server.port()))).unwrap();

    let response = crawler()
        .get_with(&url, &[("Authorization", "Bearer secret"), ("Cookie", "a=b")])
        .await
        .unwrap();

    assert_eq!(response.status(), 200);
    let rows = server.requests();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].authorization, "Bearer secret");
    assert_eq!(rows[1].authorization, "");
    assert_eq!(rows[1].cookie, "");
    assert!(rows[1].host.contains("other.test"));
}

#[laravel::test(app = common::create)]
async fn dns_rebinding_does_not_move_the_connection(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;
    let calls = Arc::new(AtomicUsize::new(0));
    let policy = UrlPolicy::default().with_allowed_hosts(["rebind.test"]).with_resolver({
        let calls = calls.clone();
        move |host| {
            let call = calls.fetch_add(1, Ordering::SeqCst) + 1;
            if host == "rebind.test" && call > 1 {
                vec!["10.0.0.1".to_owned()]
            } else {
                vec!["127.0.0.1".to_owned()]
            }
        }
    });

    let response = get(
        &Crawler::new(config(), policy),
        &format!("http://rebind.test:{}/landed", server.port()),
    )
    .await
    .unwrap();

    assert_eq!(response.status(), 200);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(server.paths(), ["/landed"]);
}

#[laravel::test(app = common::create)]
async fn parallel_requests_follow_redirects(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;
    let urls = [
        Url::parse(&server.url("/chain?i=0&n=1")).unwrap(),
        Url::parse(&server.url("/landed")).unwrap(),
    ];

    let responses = crawler().get_many(&urls).await.unwrap();

    assert_eq!(responses.len(), 2);
    assert_eq!(responses[0].status(), 200);
    assert_eq!(responses[1].status(), 200);
    assert_eq!(responses[0].url().as_str(), server.url("/chain?i=1&n=1"));
    assert!(server.paths().contains(&"/landed".to_owned()));
    assert!(server.paths().contains(&"/chain".to_owned()));
}

#[laravel::test(app = common::create)]
async fn a_parallel_batch_is_rejected_before_any_request_when_one_url_is_blocked(app: Application) {
    let _ = &app;
    let server = LocalServer::start().await;
    let urls = [
        Url::parse(&server.url("/landed")).unwrap(),
        Url::parse("http://127.0.0.1/secret").unwrap(),
    ];

    let error = crawler().get_many(&urls).await.unwrap_err();

    assert_eq!(reason(&error), Some(BlockReason::NonPublicAddress));
    assert!(server.paths().is_empty());
}
