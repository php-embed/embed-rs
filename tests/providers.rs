//! Port of `PatchFixesTest.php` and `ProviderFeaturesTest.php`.

mod common;

use std::collections::HashMap;

use common::public_embed;
use embed::Extractor;
use laravel::http::client::{self, HttpFake, Request};
use laravel::testing::prelude::*;
use serde_json::json;
use url::Url;

/// Answer `host` plus `path` with a body: HTML, or the given content type.
fn hosts(routes: &[(&str, &str, &str)]) -> HttpFake {
    let routes: HashMap<String, (String, String)> = routes
        .iter()
        .map(|(route, kind, body)| ((*route).to_owned(), ((*kind).to_owned(), (*body).to_owned())))
        .collect();

    client::fake().with("*", move |request: &Request| {
        let url = Url::parse(request.url()).unwrap();

        match routes.get(&format!("{}{}", url.host_str().unwrap_or_default(), url.path())) {
            Some((kind, body)) => client::response().header("content-type", kind).body(body.clone()),
            None => client::response().status(404),
        }
    })
}

/// Answer every request, redirecting first to `final` when it is another URL, like the
/// `Content-Location` of the PHP tests.
fn redirecting(
    handler: impl Fn(&Url) -> (&'static str, String, Option<&'static str>) + Send + Sync + 'static,
) -> HttpFake {
    client::fake().with("*", move |request: &Request| {
        let url = Url::parse(request.url()).unwrap();
        let (kind, body, last) = handler(&url);

        match last {
            Some(last) if last != url.as_str() => client::response().status(302).header("location", last),
            _ => client::response().header("content-type", kind).body(body),
        }
    })
}

const HTML: &str = "text/html";
const JSON: &str = "application/json";
const YOUTUBE_ID: &str = "dQw4w9WgXcQ";

fn page(head: &str) -> String {
    format!("<!DOCTYPE html><html><head><title>Test page</title>{head}</head><body></body></html>")
}

fn youtube_oembed(src: &str) -> String {
    json!({
        "type": "video",
        "title": "Video",
        "provider_name": "YouTube",
        "thumbnail_url": format!("https://i.ytimg.com/vi/{YOUTUBE_ID}/hqdefault.jpg"),
        "width": 200,
        "height": 113,
        "html": format!(r#"<iframe width="200" height="113" src="{src}" frameborder="0" allowfullscreen></iframe>"#),
    })
    .to_string()
}

const DEFAULT_SRC: &str = "https://www.youtube.com/embed/dQw4w9WgXcQ?feature=oembed";

async fn get(url: &str) -> Extractor {
    public_embed().get(url).await.unwrap()
}

#[laravel::test(app = common::create)]
async fn a_less_than_sign_in_the_title_is_kept(app: Application) {
    let _ = &app;
    let _http = redirecting(|_| {
        ("text/html; charset=utf-8", "<html><head><title>Tilbeh&oslash;r for brytere =&lt;250A | Effektbrytere</title></head><body></body></html>".to_owned(), None)
    });

    assert_eq!(
        get("https://shop.public.test/category").await.title(),
        Some("Tilbehør for brytere =<250A | Effektbrytere")
    );
}

#[laravel::test(app = common::create)]
async fn spaces_inside_an_image_url_are_kept(app: Application) {
    let _ = &app;
    let _http = redirecting(|_| {
        (
            "text/html; charset=utf-8",
            r#"<html><head><meta property="og:image" content="https://www.public.test/user/pages/01.home/1024-576  logo.jpg"></head><body></body></html>"#.to_owned(),
            None,
        )
    });

    let info = get("https://www.public.test/").await;

    assert_eq!(
        info.image().map(Url::as_str),
        Some("https://www.public.test/user/pages/01.home/1024-576%20%20logo.jpg")
    );
}

#[laravel::test(app = common::create)]
async fn an_image_behind_a_redirect_is_embedded_from_the_final_url(app: Application) {
    let _ = &app;
    let _http = redirecting(|_| ("image/jpeg", String::new(), Some("https://cdn.public.test/hug.jpeg")));

    let info = get("https://cdn.public.test/301/hug.jpeg").await;

    assert_eq!(info.url().as_str(), "https://cdn.public.test/hug.jpeg");
    assert_eq!(
        info.code().unwrap().html,
        r#"<img src="https://cdn.public.test/hug.jpeg" />"#
    );
}

#[laravel::test(app = common::create)]
async fn twitter_uses_the_requested_status_for_oembed(app: Application) {
    let _ = &app;

    for (url, last) in [
        (
            "https://x.com/pepephone/status/436461658601713664",
            "https://x.com/home",
        ),
        (
            "https://twitter.com/pepephone/status/436461658601713664",
            "https://x.com/x/migrate",
        ),
        (
            "https://mobile.twitter.com/pepephone/status/436461658601713664?s=20",
            "https://x.com/i/flow/login",
        ),
    ] {
        let http = redirecting(move |url| {
            if url.host_str() == Some("publish.twitter.com") {
                let oembed = json!({
                    "url": "https://twitter.com/pepephone/status/436461658601713664",
                    "author_name": "Pepephone",
                    "author_url": "https://twitter.com/pepephone",
                    "html": r#"<blockquote class="twitter-tweet"><p>Pepephone rompe la baraja</p></blockquote>"#,
                    "width": 550,
                    "type": "rich",
                    "version": "1.0",
                });
                return (JSON, oembed.to_string(), None);
            }

            (
                "text/html; charset=utf-8",
                "<html><head><title>X</title></head><body>Log in</body></html>".to_owned(),
                Some(last),
            )
        });

        let info = get(url).await;

        let oembed: Vec<Url> = http
            .sent()
            .iter()
            .map(|request| Url::parse(request.url()).unwrap())
            .filter(|url| url.host_str() == Some("publish.twitter.com"))
            .collect();
        assert_eq!(oembed.len(), 1, "{url}");
        let requested = oembed[0]
            .query_pairs()
            .find(|(key, _)| key == "url")
            .unwrap()
            .1
            .into_owned();
        assert!(
            requested.ends_with("/pepephone/status/436461658601713664"),
            "{requested}"
        );
        assert!(!requested.contains("home"));

        assert!(info.code().unwrap().html.contains("twitter-tweet"));
        assert_eq!(info.author_name(), Some("Pepephone"));
        assert_eq!(info.title(), Some("Tweet by Pepephone"));
        assert_eq!(
            info.url().as_str(),
            "https://twitter.com/pepephone/status/436461658601713664"
        );
    }
}

#[laravel::test(app = common::create)]
async fn youtube_picks_the_image(app: Application) {
    let _ = &app;
    let hq = format!("https://i.ytimg.com/vi/{YOUTUBE_ID}/hqdefault.jpg");
    let maxres = format!("https://i.ytimg.com/vi/{YOUTUBE_ID}/maxresdefault.jpg");

    for (og_image, expected) in [
        (maxres.clone(), maxres.clone()),
        (hq.clone(), hq.clone()),
        (
            "https://i.ytimg.com/vi/otherVideo1/maxresdefault.jpg".to_owned(),
            hq.clone(),
        ),
    ] {
        let _http = hosts(&[
            (
                "www.youtube.com/watch",
                HTML,
                &page(&format!(r#"<meta property="og:image" content="{og_image}">"#)),
            ),
            ("www.youtube.com/oembed", JSON, &youtube_oembed(DEFAULT_SRC)),
        ]);

        let info = get(&format!("https://www.youtube.com/watch?v={YOUTUBE_ID}")).await;

        assert_eq!(info.image().map(Url::as_str), Some(expected.as_str()), "{og_image}");
    }
}

#[laravel::test(app = common::create)]
async fn youtube_adds_the_start_and_end_times_to_the_player(app: Application) {
    let _ = &app;
    let id = YOUTUBE_ID;

    for (query, src, expected) in [
        (
            "&start=10&end=20",
            format!("https://www.youtube.com/embed/{id}?start=10&feature=oembed"),
            format!("https://www.youtube.com/embed/{id}?start=10&feature=oembed&end=20"),
        ),
        (
            "&end=1m30s",
            format!("https://www.youtube.com/embed/{id}"),
            format!("https://www.youtube.com/embed/{id}?end=90"),
        ),
        (
            "&t=1m5s&end=90",
            DEFAULT_SRC.to_owned(),
            format!("https://www.youtube.com/embed/{id}?feature=oembed&start=65&end=90"),
        ),
        ("&end=soon", DEFAULT_SRC.to_owned(), DEFAULT_SRC.to_owned()),
    ] {
        let _http = hosts(&[
            ("www.youtube.com/watch", HTML, &page("")),
            ("www.youtube.com/oembed", JSON, &youtube_oembed(&src)),
        ]);

        let info = get(&format!("https://www.youtube.com/watch?v={id}{query}")).await;
        let code = info.code().unwrap();

        assert!(
            code.html.contains(&format!(r#"src="{expected}""#)),
            "{query}: {}",
            code.html
        );
        assert_eq!((code.width, code.height), (Some(200), Some(113)));
    }
}

#[laravel::test(app = common::create)]
async fn vimeo_uses_the_full_size_thumbnail(app: Application) {
    let _ = &app;

    for (thumbnail, expected) in [
        (
            "https://i.vimeocdn.com/video/452001751-8216e0571c251a09d7a8387550942d89f7f86f6398f8ed886e639b0dd50d3c90-d_295x166?region=us",
            "https://i.vimeocdn.com/video/452001751-8216e0571c251a09d7a8387550942d89f7f86f6398f8ed886e639b0dd50d3c90-d?region=us",
        ),
        (
            "https://i.vimeocdn.com/video/452001751-8216e0571c251a09d7a8387550942d89f7f86f6398f8ed886e639b0dd50d3c90-d_640",
            "https://i.vimeocdn.com/video/452001751-8216e0571c251a09d7a8387550942d89f7f86f6398f8ed886e639b0dd50d3c90-d",
        ),
        (
            "https://i.vimeocdn.com/video/938592587_295x166.jpg",
            "https://i.vimeocdn.com/video/938592587.jpg",
        ),
        (
            "https://i.vimeocdn.com/video/938592587.jpg",
            "https://i.vimeocdn.com/video/938592587.jpg",
        ),
        (
            "https://example.com/video/938592587_295x166.jpg",
            "https://example.com/video/938592587_295x166.jpg",
        ),
    ] {
        let oembed = json!({ "type": "video", "title": "Video", "thumbnail_url": thumbnail, "thumbnail_width": 295, "thumbnail_height": 166 });
        let _http = hosts(&[
            ("vimeo.com/76979871", HTML, &page("")),
            ("vimeo.com/api/oembed.json", JSON, &oembed.to_string()),
        ]);

        assert_eq!(
            get("https://vimeo.com/76979871").await.image().map(Url::as_str),
            Some(expected),
            "{thumbnail}"
        );
    }
}

#[laravel::test(app = common::create)]
async fn google_drive_builds_a_preview_iframe(app: Application) {
    let _ = &app;
    let id = "1A2b3C4d5E6f7G8h9I0jKlMnOpQrStUvW";

    for (url, path) in [
        (
            format!("https://drive.google.com/file/d/{id}/view?usp=sharing"),
            format!("/file/d/{id}/view"),
        ),
        (
            format!("https://drive.google.com/file/d/{id}/edit"),
            format!("/file/d/{id}/edit"),
        ),
        (
            format!("https://drive.google.com/file/u/1/d/{id}/view"),
            format!("/file/u/1/d/{id}/view"),
        ),
        (format!("https://drive.google.com/open?id={id}"), "/open".to_owned()),
    ] {
        let _http = hosts(&[(
            &format!("drive.google.com{path}"),
            HTML,
            &page(r#"<meta property="og:title" content="video.mp4">"#),
        )]);

        let info = get(&url).await;
        let code = info.code().unwrap_or_else(|| panic!("{url} has no code"));

        assert_eq!(
            code.html,
            format!(
                r#"<iframe src="https://drive.google.com/file/d/{id}/preview" width="640" height="480" allow="autoplay" frameborder="0" allowfullscreen="true"></iframe>"#
            )
        );
        assert_eq!((code.width, code.height), (Some(640), Some(480)));
    }
}

#[laravel::test(app = common::create)]
async fn google_drive_without_access_or_a_folder_has_no_iframe(app: Application) {
    let _ = &app;
    let _http = hosts(&[(
        "drive.google.com/drive/folders/1A2b3C4d5E6f7G8h9I0jKlMnOpQrStUvW",
        HTML,
        &page(""),
    )]);

    assert!(
        get("https://drive.google.com/file/d/1A2b3C4d5E6f7G8h9I0jKlMnOpQrStUvW/view")
            .await
            .code()
            .is_none()
    );
    assert!(
        get("https://drive.google.com/drive/folders/1A2b3C4d5E6f7G8h9I0jKlMnOpQrStUvW")
            .await
            .code()
            .is_none()
    );
}

#[laravel::test(app = common::create)]
async fn the_provider_name_comes_from_the_page(app: Application) {
    let _ = &app;

    for (head, expected) in [
        (r#"<meta name="application-name" content="ePortugal">"#, "ePortugal"),
        (
            r#"<meta name="apple-mobile-web-app-title" content="ePortugal">"#,
            "ePortugal",
        ),
        (
            r#"<meta property="og:site_name" content="ePortugal.gov.pt"><meta name="application-name" content="ePortugal">"#,
            "ePortugal.gov.pt",
        ),
    ] {
        let _http = hosts(&[("eportugal.gov.pt/", HTML, &page(head))]);

        assert_eq!(
            get("https://eportugal.gov.pt/").await.provider_name(),
            expected,
            "{head}"
        );
    }
}

#[laravel::test(app = common::create)]
async fn the_provider_name_fallback_skips_www(app: Application) {
    let _ = &app;

    for (url, expected) in [
        ("https://www.gov.pt/", "Gov"),
        ("https://eportugal.gov.pt/", "Eportugal"),
        ("https://www.example.com/", "Example"),
        ("https://www.example.co.uk/", "Example"),
    ] {
        let host = Url::parse(url).unwrap().host_str().unwrap().to_owned();
        let _http = hosts(&[(&format!("{host}/"), HTML, &page(""))]);

        assert_eq!(get(url).await.provider_name(), expected, "{url}");
    }
}
