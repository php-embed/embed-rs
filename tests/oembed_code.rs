//! Port of `OEmbedPhotoCodeTest.php` and `MastodonIframeTest.php`.

mod common;

use common::{embed, fake_recordings, html, json, public_embed};
use embed_kit::Embed;
use embed_kit::http::{Fake, Request};
use serde_json::{Value, json};

const SANDBOX: &str = "allow-scripts allow-same-origin allow-popups allow-popups-to-escape-sandbox";

/// A page whose oEmbed endpoint answers `oembed`.
fn page_with_oembed(page: &'static str, endpoint_path: &'static str, oembed: Value) -> Fake {
    common::fake().with("*", move |request: &Request| {
        if url::Url::parse(request.url()).unwrap().path() == endpoint_path {
            json(&oembed)
        } else {
            html(page)
        }
    })
}

fn photo(oembed: Value) -> Fake {
    page_with_oembed(
        r#"<!DOCTYPE html><html><head><title>Page title</title><link rel="alternate" type="application/json+oembed" href="http://public.test/oembed?url=cat"></head><body></body></html>"#,
        "/oembed",
        oembed,
    )
}

#[tokio::test]
async fn a_photo_without_html_builds_an_image() {
    let _http = photo(json!({
        "type": "photo",
        "version": "1.0",
        "title": "Funny \"cat\" GIF",
        "url": "https://media.public.test/cat.gif",
        "width": 480,
        "height": 270,
    }));

    let info = public_embed().get("http://public.test/gifs/cat").await.unwrap();
    let code = info.code().unwrap();

    assert_eq!(
        code.html,
        r#"<img src="https://media.public.test/cat.gif" alt="Funny &quot;cat&quot; GIF" width="480" height="270" />"#
    );
    assert_eq!(code.width, Some(480));
    assert_eq!(code.height, Some(270));
}

#[tokio::test]
async fn a_photo_without_size_omits_the_dimensions() {
    let _http = photo(json!({ "type": "photo", "version": "1.0", "url": "https://media.public.test/cat.gif" }));

    let info = public_embed().get("http://public.test/gifs/cat").await.unwrap();
    let code = info.code().unwrap();

    assert_eq!(code.html, r#"<img src="https://media.public.test/cat.gif" />"#);
    assert_eq!(code.width, None);
    assert_eq!(code.height, None);
}

#[tokio::test]
async fn html_still_wins_over_the_photo_url() {
    let _http = photo(json!({
        "type": "photo",
        "version": "1.0",
        "url": "https://media.public.test/cat.gif",
        "html": "<blockquote>cat</blockquote>",
    }));

    let info = public_embed().get("http://public.test/gifs/cat").await.unwrap();

    assert_eq!(info.code().unwrap().html, "<blockquote>cat</blockquote>");
}

#[tokio::test]
async fn a_non_photo_without_html_has_no_code() {
    let _http = photo(json!({ "type": "link", "version": "1.0", "url": "https://media.public.test/cat.gif" }));

    let info = public_embed().get("http://public.test/gifs/cat").await.unwrap();

    assert!(info.code().is_none());
}

const RECORDED_POSTS: [(&str, &str); 2] = [
    (
        "https://fosstodon.org/@AkaSci/117514634840174369",
        "https://fosstodon.org/@AkaSci/117514634840174369/embed",
    ),
    (
        "https://hachyderm.io/@briancmoses/117514657412674435",
        "https://hachyderm.io/@briancmoses/117514657412674435/embed",
    ),
];

#[tokio::test]
async fn a_recorded_post_with_the_setting_is_an_iframe() {
    let (_http, _misses) = fake_recordings();
    let embed = embed().setting("mastodon:iframe", true);

    for (url, embed_url) in RECORDED_POSTS {
        let info = embed.get(url).await.unwrap();
        let code = info.code().unwrap();

        assert_eq!(
            code.html,
            format!(
                r#"<iframe src="{embed_url}" class="mastodon-embed" style="max-width: 100%; border: 0" width="400" sandbox="{SANDBOX}" allowfullscreen="allowfullscreen" loading="lazy"></iframe>"#
            )
        );
        assert_eq!(code.width, Some(400));
        assert_eq!(code.height, None);
    }
}

#[tokio::test]
async fn a_recorded_post_without_the_setting_keeps_the_blockquote() {
    let (_http, _misses) = fake_recordings();

    for (url, embed_url) in RECORDED_POSTS {
        let info = embed().get(url).await.unwrap();
        let code = info.code().unwrap();

        assert!(
            code.html.starts_with(&format!(
                r#"<blockquote class="mastodon-embed" data-embed-url="{embed_url}""#
            )),
            "{}",
            code.html
        );
        assert!(code.html.contains("embed.js"));
    }
}

fn mastodon(oembed_html: &str) -> (Fake, Embed) {
    let http = page_with_oembed(
        r#"<!DOCTYPE html><html><head><title>Post</title><link rel="alternate" type="application/json+oembed" href="https://social.test/api/oembed?url=post"></head><body></body></html>"#,
        "/api/oembed",
        json!({ "type": "rich", "version": "1.0", "html": oembed_html, "width": 400 }),
    );

    (http, public_embed().setting("mastodon:iframe", true))
}

#[tokio::test]
async fn an_embed_url_on_another_host_is_ignored() {
    let (_http, embed) =
        mastodon(r#"<blockquote class="mastodon-embed" data-embed-url="https://evil.test/@a/1/embed">x</blockquote>"#);

    let info = embed.get("https://social.test/@a/1").await.unwrap();

    assert!(info.code().unwrap().html.starts_with("<blockquote"));
}

#[tokio::test]
async fn a_non_https_embed_url_is_ignored() {
    let (_http, embed) =
        mastodon(r#"<blockquote class="mastodon-embed" data-embed-url="http://social.test/@a/1/embed">x</blockquote>"#);

    let info = embed.get("https://social.test/@a/1").await.unwrap();

    assert!(info.code().unwrap().html.starts_with("<blockquote"));
}

#[tokio::test]
async fn other_oembed_html_is_untouched() {
    let (_http, embed) = mastodon(r#"<blockquote class="twitter-tweet">x</blockquote>"#);

    let info = embed.get("https://social.test/@a/1").await.unwrap();

    assert_eq!(
        info.code().unwrap().html,
        r#"<blockquote class="twitter-tweet">x</blockquote>"#
    );
}
