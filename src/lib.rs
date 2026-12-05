//! # embed-kit
//!
//! Gets the information of any web page (title, description, image, embed code, author,
//! publication date...) from its oEmbed, Open Graph, Twitter Cards, JSON-LD, and HTML. A port
//! of [php-embed/Embed](https://github.com/php-embed/Embed) 4.8.0.
//!
//! On its own:
//!
//! ```no_run
//! # async fn example() -> Result<(), embed_kit::EmbedError> {
//! let info = embed_kit::Embed::new()
//!     .get("https://www.youtube.com/watch?v=eiHXASgRTcA")
//!     .await?;
//!
//! let title = info.title();
//! let code = info.code();
//! # Ok(()) }
//! ```
//!
//! With the `laravel` feature, install the provider in `src/app.rs` and call `embed_kit::get` as you'd
//! call `client::get`:
//!
//! ```ignore
//! use laravel::Application;
//!
//! Application::configure()
//!     .with_providers(|providers| {
//!         providers.add(embed_kit::EmbedServiceProvider);
//!     });
//! ```
//!
//! ```ignore
//! # async fn example() -> laravel::Result<()> {
//! let info = embed_kit::get("https://www.youtube.com/watch?v=eiHXASgRTcA").await?;
//! # Ok(()) }
//! ```

mod adapter;
pub mod adapters;
mod api;
mod config;
#[cfg(feature = "laravel")]
mod console;
pub mod detectors;
mod document;
mod embed;
mod embed_code;
mod errors;
mod extractor;
mod extractor_factory;
pub mod http;
pub mod json_ld;
mod linked_data;
mod metas;
pub mod oembed;
#[cfg(feature = "laravel")]
mod provider;
mod query_result;
pub mod support;

pub use adapter::{Adapter, DefaultAdapter, Page};
pub use api::{Api, Keys, Source};
pub use config::{EmbedConfig, Settings};
pub use document::Document;
pub use embed::Embed;
pub use embed_code::EmbedCode;
pub use errors::{BlockReason, EmbedError};
pub use extractor::{Extractor, PROPERTIES, format_time};
pub use extractor_factory::ExtractorFactory;
pub use http::{Crawler, Fake, IpClassifier, Request, Response, Transport, UrlPolicy, response};
pub use linked_data::LinkedData;
pub use metas::Metas;
pub use oembed::OEmbed;
#[cfg(feature = "laravel")]
pub use provider::EmbedServiceProvider;
pub use query_result::QueryResult;

/// Get the information of a page with the application's `Embed` service.
///
/// ```ignore
/// # async fn example() -> laravel::Result<()> {
/// let info = embed_kit::get("https://vimeo.com/235352744").await?;
///
/// println!("{:?} {}", info.title(), info.provider_name());
/// # Ok(()) }
/// ```
#[cfg(feature = "laravel")]
pub async fn get(url: impl AsRef<str>) -> laravel::Result<Extractor> {
    Ok(embed::service().await?.get(url.as_ref()).await?)
}

/// Get the information of several pages at once, in the same order.
#[cfg(feature = "laravel")]
pub async fn get_multi<S: AsRef<str>>(urls: impl IntoIterator<Item = S>) -> laravel::Result<Vec<Extractor>> {
    Ok(embed::service().await?.get_multi(urls).await?)
}

/// The examples of the README compile as doc tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
