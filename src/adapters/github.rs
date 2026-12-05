use crate::support::{html, match_path};
use crate::{Adapter, EmbedCode, Extractor, detectors};

/// github.com: the GeoJSON and 3D viewers for files in repositories.
pub struct Github;

impl Adapter for Github {
    fn code(&self, extractor: &Extractor) -> Option<EmbedCode> {
        detectors::code(extractor).or_else(|| {
            let path = extractor.uri().path();

            if !match_path("/*/*/blob/*", path) {
                return None;
            }

            let dirs: Vec<&str> = path.split('/').collect();
            let (username, repo, reference) = (dirs[1], dirs[2], dirs[4]);
            let file = dirs[5..].join("/");
            let extension = file
                .rsplit('/')
                .next()
                .and_then(|name| name.rsplit_once('.'))
                .map(|(_, extension)| extension);

            let viewer = match extension {
                Some("geojson") => "geojson",
                Some("stl") => "3d",
                _ => return None,
            };

            Some(EmbedCode::new(
                html(
                    "script",
                    [(
                        "src",
                        format!(
                            "https://embed.githubusercontent.com/view/{viewer}/{username}/{repo}/{reference}/{file}"
                        )
                        .into(),
                    )],
                    None,
                ),
                None,
                None,
            ))
        })
    }
}
