//! The parsed HTML of a page.

use std::fmt;
use std::sync::LazyLock;

use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use url::Url;

use crate::query_result::QueryResult;

/// The page's HTML, parsed with html5ever, like a browser does.
///
/// PHP's Embed queries the page with XPath. Rust has no XPath engine for HTML, so `select`
/// takes a CSS selector instead. Attribute values compare case-insensitively when the selector
/// adds the `i` flag (`meta[name="generator" i]`), which is what PHP's `select()` did with its
/// `$attributes` argument.
#[derive(Clone)]
pub struct Document {
    html: Html,
    base_url: Url,
}

impl fmt::Debug for Document {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Document")
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl Document {
    /// Parse a response body, decoding it with the charset of its `Content-Type` header or of
    /// the page's own `<meta charset>`.
    pub fn parse(body: &[u8], content_type: Option<&str>, base_url: Url) -> Self {
        let encoding = content_type
            .and_then(charset)
            .or_else(|| charset(&String::from_utf8_lossy(&body[..body.len().min(4096)])))
            .and_then(|label| encoding_rs::Encoding::for_label(label.as_bytes()));

        let text = match encoding {
            Some(encoding) => encoding.decode(body).0.into_owned(),
            None => match std::str::from_utf8(body) {
                Ok(text) => text.to_owned(),
                Err(_) => encoding_rs::WINDOWS_1252.decode(body).0.into_owned(),
            },
        };

        Self::from_html(&text, base_url)
    }

    /// Parse an HTML string.
    pub fn from_html(html: &str, base_url: Url) -> Self {
        // Keep line breaks when the text of a node is read.
        let html = html.replace("<br>", "\n<br>").replace("<br ", "\n<br ");

        Self {
            html: parse(&html),
            base_url,
        }
    }

    /// The URL that relative URLs resolve against.
    pub fn base_url(&self) -> &Url {
        &self.base_url
    }

    /// The parsed tree, to use scraper directly.
    pub fn html(&self) -> &Html {
        &self.html
    }

    /// Select the elements matching a CSS selector.
    ///
    /// ```
    /// # use embed_kit::Document;
    /// # let document = Document::from_html("<title>Hola</title>", "https://example.com".parse().unwrap());
    /// assert_eq!(document.select("head title").str(None).as_deref(), Some("Hola"));
    /// ```
    pub fn select(&self, selector: &str) -> QueryResult<'_> {
        let nodes = match Selector::parse(selector) {
            Ok(selector) => self.html.select(&selector).collect(),
            Err(_) => Vec::new(),
        };

        QueryResult::new(nodes, &self.base_url)
    }

    /// Select the elements matching a CSS selector inside another element.
    pub fn select_in<'a>(&'a self, context: ElementRef<'a>, selector: &str) -> QueryResult<'a> {
        let nodes = match Selector::parse(selector) {
            Ok(selector) => context.select(&selector).collect(),
            Err(_) => Vec::new(),
        };

        QueryResult::new(nodes, &self.base_url)
    }

    /// Select `tag` elements whose attributes have these values, ignoring case.
    pub fn select_with(&self, tag: &str, attributes: &[(&str, &str)]) -> QueryResult<'_> {
        self.select(&selector_with(tag, attributes))
    }

    /// The URL of a `<link>` with this `rel`, like `Document::link()`.
    pub fn link(&self, rel: &str, extra: &[(&str, &str)]) -> Option<Url> {
        let mut attributes = vec![("rel", rel)];
        attributes.extend_from_slice(extra);

        self.select_with("link", &attributes).url(Some("href"))
    }

    /// The text of the page's `<title>`, like `select('.//head/title')->str()`.
    ///
    /// A page parsed without scripts may move its `<title>` out of `<head>`, when the
    /// `<head>` has a `<noscript>` with an image, so any `<title>` outside an `<svg>` counts.
    pub fn title(&self) -> Option<String> {
        self.select("title")
            .filter(|node| {
                !node
                    .ancestors()
                    .filter_map(scraper::ElementRef::wrap)
                    .any(|ancestor| ancestor.value().name() == "svg")
            })
            .str(None)
    }

    /// Remove every element matching a CSS selector.
    pub fn remove(&mut self, selector: &str) {
        let Ok(selector) = Selector::parse(selector) else {
            return;
        };

        let ids: Vec<_> = self.html.select(&selector).map(|element| element.id()).collect();

        for id in ids {
            if let Some(mut node) = self.html.tree.get_mut(id) {
                node.detach();
            }
        }
    }
}

impl fmt::Display for Document {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.html.html())
    }
}

/// Build a selector for `tag` with case-insensitive attribute values.
pub fn selector_with(tag: &str, attributes: &[(&str, &str)]) -> String {
    let mut selector = tag.to_owned();

    for (name, value) in attributes {
        let value = value.to_lowercase().replace('\\', "\\\\").replace('"', "\\\"");
        selector.push_str(&format!("[{name}=\"{value}\" i]"));
    }

    selector
}

fn charset(text: &str) -> Option<String> {
    static CHARSET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)charset=(?:"|')?([^\s;"'>]*)"#).unwrap());

    let found = CHARSET.captures(text)?.get(1)?.as_str().trim_matches(',');

    (!found.is_empty() && found != "0").then(|| found.to_owned())
}

/// Parse a document like a browser without scripts, as libxml does: the content of
/// `<noscript>` is markup, so a `<meta http-equiv="refresh">` inside it is found.
fn parse(html: &str) -> Html {
    use html5ever::tendril::TendrilSink;
    use html5ever::tree_builder::TreeBuilderOpts;
    use html5ever::{ParseOpts, parse_document};

    let options = ParseOpts {
        tree_builder: TreeBuilderOpts {
            scripting_enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };

    parse_document(scraper::HtmlTreeSink::new(Html::new_document()), options).one(html)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(html: &str) -> Document {
        Document::from_html(html, Url::parse("https://example.com/page").unwrap())
    }

    #[test]
    fn links_resolve_and_ignore_case() {
        let document = document(r#"<head><link REL="Shortcut Icon" href="/fav.png"></head>"#);

        assert_eq!(
            document.link("shortcut icon", &[]).unwrap().as_str(),
            "https://example.com/fav.png"
        );
    }

    #[test]
    fn latin1_pages_decode() {
        let body = b"<html><head><title>Espa\xf1a</title></head></html>";
        let document = Document::parse(
            body,
            Some("text/html; charset=ISO-8859-1"),
            Url::parse("https://e.com").unwrap(),
        );

        assert_eq!(document.select("title").str(None).as_deref(), Some("España"));
    }

    #[test]
    fn elements_can_be_removed() {
        let mut document = document("<body><p class=a>uno</p><p>dos</p></body>");
        document.remove("p.a");

        assert_eq!(document.select("p").str_all(None), vec!["dos".to_owned()]);
    }
}
