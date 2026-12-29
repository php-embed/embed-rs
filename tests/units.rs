//! Port of `EmbedCodeTest.php`, `FunctionsTest.php`, `DocumentTest.php`,
//! `AuthorUrlEmptyStringTest.php` and `MultipleRequestsTest.php`.

mod common;

use common::{embed, fake_recordings, html, json, page, public_embed};
use embed_kit::EmbedCode;
use embed_kit::http::Request;
use embed_kit::support::{clean, is_http, resolve_uri};
use serde_json::json;
use url::Url;

#[tokio::test]
async fn the_embed_code_ratio_is_the_height_as_a_percentage_of_the_width() {
    let ratio = EmbedCode::new("<iframe></iframe>", Some(380), Some(120)).ratio.unwrap();
    assert!((ratio - 31.579).abs() < 0.001);

    for (width, height) in [
        (None, Some(400)),
        (Some(0), Some(400)),
        (Some(400), None),
        (Some(400), Some(0)),
        (Some(0), Some(0)),
        (None, None),
    ] {
        assert_eq!(
            EmbedCode::new("<iframe></iframe>", width, height).ratio,
            None,
            "{width:?} x {height:?}"
        );
    }
}

#[tokio::test]
async fn the_embed_code_serializes_to_json() {
    let json = serde_json::to_value(EmbedCode::new("<div>test</div>", Some(640), Some(480))).unwrap();

    assert_eq!(json["html"], "<div>test</div>");
    assert_eq!(json["width"], 640);
    assert_eq!(json["height"], 480);
    assert!((json["ratio"].as_f64().unwrap() - 75.0).abs() < 0.001);
}

#[tokio::test]
async fn the_embed_code_is_its_html_as_a_string() {
    let html = r#"<iframe src="https://example.com"></iframe>"#;

    assert_eq!(EmbedCode::new(html, Some(640), Some(480)).to_string(), html);

    let code = EmbedCode::new("<p>content</p>", None, None);
    assert_eq!(code.html, "<p>content</p>");
    assert_eq!((code.width, code.height, code.ratio), (None, None, None));
}

#[tokio::test]
async fn is_http_knows_web_urls() {
    for (url, expected) in [
        ("https://foo.com", true),
        ("http://foo.com", true),
        ("mailto:foo@example.com", false),
        ("tel:+1234567890", false),
        ("data:foo", false),
        ("./foo", true),
        ("/foo", true),
        ("../foo", true),
        ("foo.com", true),
        ("//foo.com", true),
    ] {
        assert_eq!(is_http(url), expected, "{url}");
    }
}

#[tokio::test]
async fn resolve_uri_keeps_the_base_port() {
    let base = Url::parse("http://h:8080/a/b").unwrap();
    let resolve = |uri| resolve_uri(&base, uri).unwrap().to_string();

    assert_eq!(resolve("/x"), "http://h:8080/x");
    assert_eq!(resolve("c"), "http://h:8080/a/c");
    assert_eq!(resolve("//cdn.example/favicon.ico"), "http://cdn.example/favicon.ico");
    assert_eq!(resolve("https://other.example:9/z"), "https://other.example:9/z");
}

#[tokio::test]
async fn resolve_uri_follows_rfc_3986_examples() {
    // RFC 3986, section 5.4. The fragment is always removed.
    let base = Url::parse("http://a/b/c/d;p?q").unwrap();

    for (uri, expected) in [
        ("g", "http://a/b/c/g"),
        ("./g", "http://a/b/c/g"),
        ("g/", "http://a/b/c/g/"),
        ("/g", "http://a/g"),
        ("//g", "http://g/"),
        ("?y", "http://a/b/c/d;p?y"),
        ("g?y", "http://a/b/c/g?y"),
        ("#s", "http://a/b/c/d;p?q"),
        ("g?y#s", "http://a/b/c/g?y"),
        ("", "http://a/b/c/d;p?q"),
        (".", "http://a/b/c/"),
        ("./", "http://a/b/c/"),
        ("..", "http://a/b/"),
        ("../", "http://a/b/"),
        ("../g", "http://a/b/g"),
        ("../..", "http://a/"),
        ("../../", "http://a/"),
        ("../../g", "http://a/g"),
        ("../../../g", "http://a/g"),
        ("g.", "http://a/b/c/g."),
        ("..g", "http://a/b/c/..g"),
        ("./g/.", "http://a/b/c/g/"),
        ("g/../h", "http://a/b/c/h"),
        ("http://x?y", "http://x/?y"),
    ] {
        assert_eq!(resolve_uri(&base, uri).unwrap().as_str(), expected, "{uri:?}");
    }
}

#[tokio::test]
async fn clean_keeps_a_less_than_sign_that_is_not_a_tag() {
    assert_eq!(
        clean("Brytere =&lt;250A | Shop", false).as_deref(),
        Some("Brytere =<250A | Shop")
    );
    assert_eq!(clean("1 < 2 and 3 &lt;= 4", false).as_deref(), Some("1 < 2 and 3 <= 4"));
    assert_eq!(
        clean(r#"<b>Bold</b> <img src="x"/>text<!-- c -->"#, false).as_deref(),
        Some("Bold text")
    );
    assert_eq!(
        clean("&lt;script&gt;alert(1)&lt;/script&gt;Hi", false).as_deref(),
        Some("alert(1)Hi")
    );
}

#[tokio::test]
async fn the_document_selects_and_removes_elements() {
    let (_http, _misses) = fake_recordings();

    let info = embed().get("http://www.wired.com/?p=2064839").await.unwrap();
    let mut document = info.document().clone();

    assert_eq!(document.select("p").nodes().len(), 3);
    document.remove("p");
    assert_eq!(document.select("p").nodes().len(), 0);
}

#[tokio::test]
async fn the_document_supports_selector_lists() {
    let (_http, _misses) = fake_recordings();
    let selector = "[aria-hidden],[hidden],meta,style,canvas,svg,form,script,template,link,.hidden";

    let info = embed()
        .get("https://css-tricks.com/css-scrollbar-with-progress-meter/")
        .await
        .unwrap();
    let mut document = info.document().clone();

    // PHP counts 113: libxml (HTML4) ends a `<script>` at the first `</` of a JavaScript string
    // like `'</scr' + 'ipt>'`, and reads the `document.write('<script ...>')` that follow as
    // three more elements. html5ever, like browsers, keeps them as script text.
    assert_eq!(document.select(selector).nodes().len(), 110);
    document.remove(selector);
    assert_eq!(document.select(selector).nodes().len(), 0);
}

#[tokio::test]
async fn an_empty_or_zero_username_does_not_build_an_author_url() {
    for owner in ["", "0"] {
        let _http = common::fake().with("*", move |request: &Request| {
            if request.url().ends_with(".json") {
                json(&json!({ "owner": owner }))
            } else {
                html(page(""))
            }
        });

        let info = public_embed()
            .get("https://gist.github.com/someone/7749998")
            .await
            .unwrap();

        assert!(info.author_url().is_none(), "{owner:?}");
    }
}

#[tokio::test]
async fn several_urls_are_requested_in_parallel() {
    let (_http, _misses) = fake_recordings();

    let infos = embed()
        .get_multi([
            "https://oscarotero.com",
            "https://github.com/oscarotero",
            "https://twitter.com/misteroom",
        ])
        .await
        .unwrap();

    assert_eq!(infos.len(), 3);
    assert_eq!(infos[0].url().as_str(), "https://oscarotero.com/");
    assert_eq!(infos[0].title(), Some("Óscar Otero - Digital designer and developer"));
    assert_eq!(infos[1].url().as_str(), "https://github.com/oscarotero");
    assert_eq!(infos[1].title(), Some("oscarotero - Overview"));
    assert_eq!(infos[2].url().as_str(), "https://x.com/misteroom");
    assert_eq!(infos[2].language(), Some("en"));
}
