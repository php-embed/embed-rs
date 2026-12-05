//! Requests to the pages, oEmbed endpoints, and APIs.
//!
//! The [`Crawler`] checks every URL with the [`UrlPolicy`], follows redirects, and hands each
//! request to a [`Transport`]: `reqwest` on its own, Laravel's HTTP client inside a Laravel
//! Rust application, or a [`Fake`] in tests.

mod crawler;
mod fake;
mod ip_classifier;
mod response;
mod transport;
mod url_policy;

pub use crawler::Crawler;
pub use fake::{Fake, FakeHandler, FakeResponse, response};
pub use ip_classifier::IpClassifier;
pub use response::Response;
#[cfg(feature = "laravel")]
pub use transport::LaravelTransport;
pub use transport::{Request, ReqwestTransport, Transport};
pub use url_policy::UrlPolicy;
