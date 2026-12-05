//! Port of `SsrfEmbedTest.php` and `VimeoRefererTest.php`.

mod common;

use common::{html, json, paths, public_embed};
use embed::{BlockReason, EmbedError, Source};
use laravel::http::client::{self, Request};
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test(app = common::create)]
async fn relative_resources_stay_absolute_and_are_not_fetched(app: Application) {
    let _ = &app;
    let http = client::fake().with("*", |request: &Request| {
        if request.url().ends_with("/oembed.json") {
            return json(&json!({ "title": "From oEmbed", "type": "link" }));
        }

        html(
            r#"<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<title>Page title</title>
<meta property="og:image" content="/images/pic.jpg">
<link rel="icon" href="//cdn.example/favicon.ico">
<link rel="alternate" hreflang="es" href="/es">
<link rel="alternate" type="application/json+oembed" href="/oembed.json">
</head>
<body></body>
</html>"#,
        )
    });

    let info = public_embed().get("http://public.test/article").await.unwrap();

    assert_eq!(info.title(), Some("From oEmbed"));
    assert_eq!(
        info.image().map(|url| url.as_str()),
        Some("http://public.test/images/pic.jpg")
    );
    assert_eq!(info.favicon().as_str(), "http://cdn.example/favicon.ico");
    assert_eq!(info.languages()["es"].as_str(), "http://public.test/es");
    assert_eq!(paths(&http), ["public.test/article", "public.test/oembed.json"]);
}

#[laravel::test(app = common::create)]
async fn a_blocked_oembed_endpoint_is_skipped(app: Application) {
    let _ = &app;
    let http = client::fake().with(
        "*",
        html(
            r#"<html><head><title>Stay here</title><link rel="alternate" type="application/json+oembed" href="http://127.0.0.1/leak.json"></head></html>"#,
        ),
    );

    let info = public_embed().get("http://public.test/page").await.unwrap();

    assert_eq!(info.title(), Some("Stay here"));
    assert!(info.oembed().all().is_empty());
    assert_eq!(paths(&http), ["public.test/page"]);
}

#[laravel::test(app = common::create)]
async fn a_blocked_meta_refresh_is_ignored(app: Application) {
    let _ = &app;
    let http = client::fake().with(
        "*",
        html(r#"<html><head><title>Stay</title><meta http-equiv="refresh" content="0;url=http://127.0.0.1/internal"></head></html>"#),
    );

    let info = public_embed().get("http://public.test/refresh").await.unwrap();

    assert_eq!(info.title(), Some("Stay"));
    http.assert_sent_count(1);
}

#[laravel::test(app = common::create)]
async fn the_client_does_not_receive_a_blocked_url(app: Application) {
    let _ = &app;
    let http = client::fake().with("*", html("<html></html>"));

    let error = public_embed().get("http://127.0.0.1/secret").await.unwrap_err();

    assert!(
        matches!(
            error,
            EmbedError::Blocked {
                reason: BlockReason::NonPublicAddress,
                ..
            }
        ),
        "{error:?}"
    );
    http.assert_nothing_sent();
}

#[laravel::test(app = common::create)]
async fn every_parallel_url_is_validated_before_sending(app: Application) {
    let _ = &app;
    let http = client::fake().with("*", html("<html></html>"));

    let error = public_embed()
        .get_multi(["http://public.test/a", "http://127.0.0.1/secret"])
        .await
        .unwrap_err();

    assert!(
        matches!(
            error,
            EmbedError::Blocked {
                reason: BlockReason::NonPublicAddress,
                ..
            }
        ),
        "{error:?}"
    );
    http.assert_nothing_sent();
}

#[laravel::test(app = common::create)]
async fn a_redirect_to_a_private_address_is_blocked(app: Application) {
    let _ = &app;
    let http = client::fake().with("*", |request: &Request| {
        if request.url().contains("public.test") {
            client::response()
                .status(302)
                .header("location", "http://169.254.169.254/latest/meta-data")
        } else {
            client::response().body("secret")
        }
    });

    let error = public_embed().get("http://public.test/go").await.unwrap_err();

    assert!(
        matches!(
            error,
            EmbedError::Blocked {
                reason: BlockReason::NonPublicAddress,
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(paths(&http), ["public.test/go"]);
}

const ALLOWED: &str = "https://allowed.example/";

/// The Vimeo oEmbed endpoint returns the full data only with a Referer of an allowed domain.
fn vimeo(oembed_status: u16) -> laravel::http::client::HttpFake {
    client::fake().with("*", move |request: &Request| {
        if !request.url().contains("/api/oembed.json") {
            return html("<!DOCTYPE html><html><head><title>Vimeo</title></head><body></body></html>");
        }

        if oembed_status != 200 {
            return client::response()
                .status(oembed_status)
                .header("content-type", "text/html")
                .body("404 Not Found");
        }

        let mut data = json!({
            "type": "video",
            "version": "1.0",
            "provider_name": "Vimeo",
            "provider_url": "https://vimeo.com/",
            "html": r#"<iframe src="https://player.vimeo.com/video/304219740" width="640" height="360"></iframe>"#,
            "width": 640,
            "height": 360,
            "video_id": 304_219_740,
        });

        if request.header("referer") == Some(ALLOWED) {
            data["title"] = json!("Private video");
            data["thumbnail_url"] = json!("https://i.vimeocdn.test/video/304219740.jpg");
            data["domain_status_code"] = json!(200);
        } else {
            data["domain_status_code"] = json!(403);
        }

        json(&data)
    })
}

#[laravel::test(app = common::create)]
async fn the_referer_of_the_crawler_reaches_the_oembed_endpoint(app: Application) {
    let _ = &app;
    let http = vimeo(200);

    let info = public_embed()
        .header("Referer", ALLOWED)
        .get("https://vimeo.com/304219740")
        .await
        .unwrap();

    assert_eq!(info.title(), Some("Private video"));
    assert_eq!(info.oembed().int("domain_status_code"), Some(200));
    assert_eq!(
        info.image().map(|url| url.as_str()),
        Some("https://i.vimeocdn.test/video/304219740.jpg")
    );

    let endpoints: Vec<_> = http
        .sent()
        .into_iter()
        .filter(|request| request.url().contains("/api/oembed.json"))
        .collect();
    assert_eq!(endpoints.len(), 1);
    assert_eq!(endpoints[0].header("referer"), Some(ALLOWED));
}

#[laravel::test(app = common::create)]
async fn without_referer_the_response_is_simplified(app: Application) {
    let _ = &app;
    let _http = vimeo(200);

    let info = public_embed().get("https://vimeo.com/304219740").await.unwrap();

    assert!(!info.oembed().all().is_empty());
    assert_eq!(info.oembed().int("domain_status_code"), Some(403));
    assert_eq!(info.oembed().str("title"), None);
    assert!(info.code().is_some());
}

#[laravel::test(app = common::create)]
async fn a_failed_oembed_request_returns_no_data(app: Application) {
    let _ = &app;
    let _http = vimeo(404);

    let info = public_embed().get("https://vimeo.com/304219740").await.unwrap();

    assert!(info.oembed().all().is_empty());
}
