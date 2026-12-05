//! Shared helpers for the package tests: the recorded responses of the PHP test suite,
//! answered by a [`Fake`] transport, without network.

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use base64::Engine;
pub use embed_kit::http::response;
use embed_kit::http::{Fake, FakeHandler, FakeResponse, Request, Transport};
use embed_kit::{Embed, EmbedError, UrlPolicy};
use md5::{Digest, Md5};
use serde_json::Value;
use url::Url;

thread_local! {
    static FAKE: RefCell<Option<Fake>> = const { RefCell::new(None) };
}

/// Answer the requests of this test with a fake, like `client::fake()` does in an
/// application: the services built by [`embed()`] and [`public_embed()`] use it.
pub fn fake() -> Fake {
    let fake = Fake::new();
    FAKE.with(|current| *current.borrow_mut() = Some(fake.clone()));
    fake
}

/// Answer every request with this handler.
pub fn fake_all(handler: impl Into<FakeHandler>) -> Fake {
    fake().with("*", handler)
}

/// The transport of the test services: the fake of the current test.
#[derive(Debug, Clone, Copy)]
struct CurrentFake;

#[async_trait]
impl Transport for CurrentFake {
    async fn send(&self, request: &Request) -> Result<embed_kit::Response, EmbedError> {
        let fake = FAKE.with(|current| current.borrow().clone());
        let fake = fake.expect("call common::fake() before sending requests");

        fake.send(request).await
    }
}

/// The service as the PHP `PagesTestCase` builds it: every host resolves to `8.8.8.8`, so the
/// recorded pages don't depend on live DNS.
pub fn embed() -> Embed {
    Embed::new()
        .url_policy(UrlPolicy::default().with_resolver(|_| vec!["8.8.8.8".to_owned()]))
        .transport(CurrentFake)
}

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Encode like Guzzle's `Uri`, which wrote the names of the recorded files.
fn guzzle_encode(value: &str, query: bool) -> String {
    let mut encoded = String::new();

    for character in value.chars() {
        let allowed = character.is_ascii_alphanumeric()
            || "-._~!$&'()*+,;=:@/%".contains(character)
            || (query && character == '?');

        if allowed {
            encoded.push(character);
        } else {
            let mut buffer = [0; 4];
            for byte in character.encode_utf8(&mut buffer).bytes() {
                encoded.push_str(&format!("%{byte:02X}"));
            }
        }
    }

    encoded
}

/// The name of a recorded file, like `FileClient::getFilename()`, without the extension.
pub fn file_name(url: &Url) -> Vec<String> {
    let host = url.host_str().unwrap_or_default().to_lowercase();
    let mut names = Vec::new();
    let separators = regex::Regex::new(r"[^\w.-]+").unwrap();

    for guzzle in [false, true] {
        let path = if guzzle {
            guzzle_encode(url.path(), false)
        } else {
            url.path().to_owned()
        };
        let path = separators
            .replace_all(&path.to_lowercase(), "-")
            .trim_matches('-')
            .to_owned();

        let name = match url.query().filter(|query| !query.is_empty()) {
            Some(query) => {
                let query = if guzzle {
                    guzzle_encode(query, true)
                } else {
                    query.to_owned()
                };
                format!("{host}.{path}.{:x}", Md5::digest(query.as_bytes()))
            }
            None => format!("{host}.{path}"),
        };

        if !names.contains(&name) {
            names.push(name);
        }
    }

    names
}

/// The recorded response of a URL, if the PHP suite recorded one.
pub fn cached(url: &Url) -> Option<Value> {
    file_name(url).into_iter().find_map(|name| {
        let path = fixtures().join("cache").join(format!("{name}.json"));
        serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
    })
}

/// What the PHP suite expects for a requested URL.
pub fn expected(url: &Url) -> Option<Value> {
    file_name(url).into_iter().find_map(|name| {
        let path = fixtures().join("expected").join(format!("{name}.json"));
        serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
    })
}

/// The URLs that had no recording.
pub type Misses = Arc<Mutex<Vec<String>>>;

/// Answer every request with the PHP suite's recordings.
///
/// A recording made after redirects answers with a `302` to where it ended, and the
/// recording answers that second request, so the crawler follows the same hops.
pub fn fake_recordings() -> (Fake, Misses) {
    let redirects: Arc<Mutex<HashMap<String, Value>>> = Arc::default();
    let misses: Misses = Arc::default();
    let seen = misses.clone();

    let http = fake_all(move |request: &Request| -> FakeResponse {
        let url = Url::parse(request.url()).expect("requests have valid URLs");

        if let Some(recording) = redirects.lock().unwrap().remove(url.as_str()) {
            return respond(&recording);
        }

        let Some(recording) = cached(&url) else {
            seen.lock().unwrap().push(url.to_string());
            return response().status(404);
        };

        let location = recording["headers"]["Content-Location"]
            .as_array()
            .and_then(|locations| locations.last())
            .and_then(Value::as_str)
            .and_then(|location| Url::parse(location).ok());

        match location {
            Some(location) if location != url => {
                redirects.lock().unwrap().insert(location.to_string(), recording);
                response().status(302).header("location", location.as_str())
            }
            _ => respond(&recording),
        }
    });

    (http, misses)
}

fn respond(recording: &Value) -> FakeResponse {
    let status = recording["statusCode"].as_u64().unwrap_or(200) as u16;
    let body = base64::engine::general_purpose::STANDARD
        .decode(recording["body"].as_str().unwrap_or_default())
        .unwrap_or_default();

    let mut response = response().status(status).body(body);

    if let Some(headers) = recording["headers"].as_object() {
        for (name, values) in headers {
            let lower = name.to_lowercase();
            if [
                "location",
                "content-location",
                "content-length",
                "content-encoding",
                "transfer-encoding",
                "x-request-time",
                "set-cookie",
            ]
            .contains(&lower.as_str())
            {
                continue;
            }

            for value in values.as_array().into_iter().flatten().filter_map(Value::as_str) {
                response = response.header(&lower, value);
            }
        }
    }

    response
}

/// The service as the PHP unit tests build it: every host resolves to the public `1.1.1.1`.
pub fn public_embed() -> Embed {
    Embed::new()
        .url_policy(UrlPolicy::default().with_resolver(|_| vec!["1.1.1.1".to_owned()]))
        .transport(CurrentFake)
}

/// An HTML response, like the `htmlClient()` of the PHP tests.
pub fn html(body: impl Into<String>) -> FakeResponse {
    response().header("content-type", "text/html").body(body.into())
}

/// A JSON response.
pub fn json(body: &Value) -> FakeResponse {
    response()
        .header("content-type", "application/json")
        .body(body.to_string())
}

/// `host` plus `path` of every request the fake received, like `$client->requests`.
pub fn paths(http: &Fake) -> Vec<String> {
    http.sent()
        .iter()
        .map(|request| {
            let url = Url::parse(request.url()).unwrap();
            format!("{}{}", url.host_str().unwrap_or_default(), url.path())
        })
        .collect()
}

/// Answer each path with its body, like the `embed(array $routes)` helper of the PHP tests.
/// Paths under `/api/` are JSON, the rest HTML, and unknown paths get `missing`.
pub fn routes(routes: &[(&str, &str)], missing: u16) -> Fake {
    let routes: HashMap<String, String> = routes
        .iter()
        .map(|(path, body)| ((*path).to_owned(), (*body).to_owned()))
        .collect();

    fake_all(move |request: &Request| {
        let path = Url::parse(request.url()).unwrap().path().to_owned();

        match routes.get(&path) {
            Some(body) if path.starts_with("/api/") => {
                response().header("content-type", "application/json").body(body.clone())
            }
            Some(body) => response().header("content-type", "text/html").body(body.clone()),
            None => response().status(missing),
        }
    })
}

/// A page with this markup in its `<head>`.
pub fn page(head: &str) -> String {
    format!("<!DOCTYPE html><html><head><title>Page title</title>{head}</head><body></body></html>")
}
