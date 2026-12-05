//! Port of `JsonLdRemoteContextTest.php`. The Rust loader never opens files or connections,
//! so every case also checks that the page was the only request.

mod common;

use common::{html, paths, public_embed};
use embed::Source;
use embed::json_ld::DocumentLoader;
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn page(context: Value) -> String {
    let data = json!({ "@context": context, "@type": "Article", "datePublished": "2017-09-14T10:20:35+00:00" });

    format!(
        r#"<!DOCTYPE html><html><head><meta charset="utf-8"><title>Page title</title><script type="application/ld+json">{data}</script></head><body></body></html>"#
    )
}

fn published(info: &embed::Extractor) -> Option<String> {
    info.published_time()
        .map(|time| time.strftime("%Y-%m-%d %H:%M:%S").to_string())
}

#[laravel::test(app = common::create)]
async fn a_loopback_context_is_not_requested(app: Application) {
    let _ = &app;
    let http = client::fake().with("*", html(page(json!("http://127.0.0.1:8080/go?to=/secret"))));

    let info = public_embed().get("http://public.test/article").await.unwrap();

    assert_eq!(info.title(), Some("Page title"));
    assert_eq!(info.published_time(), None);
    assert_eq!(paths(&http), ["public.test/article"]);
}

#[laravel::test(app = common::create)]
async fn the_schema_org_context_resolves_without_network(app: Application) {
    let _ = &app;

    for context in [
        "http://schema.org",
        "https://schema.org",
        "http://schema.org/",
        "https://schema.org/",
        "http://www.schema.org",
        "https://www.schema.org/",
        "http://schema.googleapis.com/",
        "https://schema.googleapis.com",
        "https://SCHEMA.ORG/docs/jsonldcontext.json",
        "https://schema.org/docs/jsonldcontext.jsonld",
        "http://www.schema.org/docs/jsonldcontext.jsonld/",
        "https://schema.googleapis.com/docs/jsonldcontext.jsonld",
        "https://schema.org/docs/jsonldcontext.json.jsonld",
        "https://schema.org/.jsonld",
        "https://schema.org/docs/jsonldcontext.jsonld?hl=en#vocab",
    ] {
        let http = client::fake().with("*", html(page(json!(context))));

        let info = public_embed().get("http://public.test/article").await.unwrap();

        assert_eq!(published(&info).as_deref(), Some("2017-09-14 10:20:35"), "{context}");
        assert_eq!(
            info.linked_data().str("datePublished").as_deref(),
            Some("2017-09-14T10:20:35+00:00")
        );
        assert_eq!(paths(&http), ["public.test/article"]);
    }
}

#[laravel::test(app = common::create)]
async fn the_schema_org_context_in_an_array_still_resolves(app: Application) {
    let _ = &app;
    let http = client::fake().with("*", html(page(json!(["https://schema.org/", { "@language": "en" }]))));

    let info = public_embed().get("http://public.test/article").await.unwrap();

    assert_eq!(published(&info).as_deref(), Some("2017-09-14 10:20:35"));
    assert_eq!(paths(&http), ["public.test/article"]);
}

#[laravel::test(app = common::create)]
async fn an_unknown_context_does_not_break_the_extraction(app: Application) {
    let _ = &app;

    for context in [
        "https://example.test/context.jsonld",
        "https://schema.org/Person",
        "https://schema.org.evil.com/docs/jsonldcontext.jsonld",
        "http://127.0.0.1/context.jsonld",
        "http://169.254.169.254/latest/meta-data/",
        "file:///etc/passwd",
    ] {
        let http = client::fake().with("*", html(page(json!(context))));

        let info = public_embed().get("http://public.test/article").await.unwrap();

        assert_eq!(info.title(), Some("Page title"), "{context}");
        assert_eq!(info.published_time(), None);
        assert_eq!(info.linked_data().str("datePublished"), None);
        assert_eq!(paths(&http), ["public.test/article"]);
    }
}

#[laravel::test(app = common::create)]
async fn malformed_json_ld_does_not_break_the_extraction(app: Application) {
    let _ = &app;
    let invalid_json = r#"<!DOCTYPE html><html><head><title>Page title</title><script type="application/ld+json">{not json</script></head></html>"#;

    for body in [invalid_json.to_owned(), page(json!({ "@vocab": [] }))] {
        let http = client::fake().with("*", html(body));

        let info = public_embed().get("http://public.test/article").await.unwrap();

        assert_eq!(info.title(), Some("Page title"));
        assert_eq!(info.published_time(), None);
        http.assert_sent_count(1);
    }
}

#[laravel::test]
async fn the_loader_does_not_read_local_files_or_remote_urls() {
    let path = std::env::temp_dir().join(format!("embed-jsonld-{}", std::process::id()));
    std::fs::write(&path, "SENTINEL-DO-NOT-LOAD").unwrap();
    let loader = DocumentLoader;

    for target in [
        path.display().to_string(),
        format!("file://{}", path.display()),
        "http://127.0.0.1:8080/secret".to_owned(),
        "https://example.test/context.jsonld".to_owned(),
        "https://schema.org/Person".to_owned(),
    ] {
        let error = loader.load_document(&target).unwrap_err();
        assert!(!error.to_string().contains("SENTINEL-DO-NOT-LOAD"), "{target}");
    }

    let remote = loader
        .load_document("https://schema.org/docs/jsonldcontext.jsonld")
        .unwrap();
    assert_eq!(remote["@context"]["@vocab"], "http://schema.org/");

    std::fs::remove_file(&path).unwrap();
}
