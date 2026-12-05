//! The HTML code to embed a page.

use std::fmt;

use serde::Serialize;

/// The code to embed a page, with its size when it's known.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EmbedCode {
    /// The HTML code.
    pub html: String,
    /// The width in pixels.
    pub width: Option<i64>,
    /// The height in pixels.
    pub height: Option<i64>,
    /// The height as a percentage of the width, rounded to three decimals.
    pub ratio: Option<f64>,
}

impl EmbedCode {
    /// Code with an optional size. The ratio is computed when both sides are known.
    pub fn new(html: impl Into<String>, width: Option<i64>, height: Option<i64>) -> Self {
        let ratio = match (width, height) {
            (Some(width), Some(height)) if width != 0 && height != 0 => {
                Some(((height as f64 / width as f64) * 100.0 * 1000.0).round() / 1000.0)
            }
            _ => None,
        };

        Self {
            html: html.into(),
            width,
            height,
            ratio,
        }
    }
}

impl fmt::Display for EmbedCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.html)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratio_is_computed() {
        assert_eq!(EmbedCode::new("x", Some(640), Some(360)).ratio, Some(56.25));
        assert_eq!(EmbedCode::new("x", Some(200), Some(150)).ratio, Some(75.0));
        assert_eq!(EmbedCode::new("x", Some(0), Some(360)).ratio, None);
        assert_eq!(EmbedCode::new("x", None, Some(360)).ratio, None);
        assert_eq!(EmbedCode::new("<b>x</b>", None, None).to_string(), "<b>x</b>");
    }
}
