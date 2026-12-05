//! Embed on its own, without Laravel Rust.
//!
//! ```sh
//! cargo run --example standalone -- https://www.youtube.com/watch?v=eiHXASgRTcA
//! ```

use std::time::Duration;

use embed_kit::Embed;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let urls: Vec<String> = std::env::args().skip(1).collect();
    let urls = if urls.is_empty() {
        vec!["https://www.youtube.com/watch?v=eiHXASgRTcA".to_owned()]
    } else {
        urls
    };

    let embed = Embed::new()
        .timeout(Duration::from_secs(15))
        .setting("twitch:parent", "example.com");

    for info in embed.get_multi(&urls).await? {
        println!("{}", serde_json::to_string_pretty(&info)?);
    }

    Ok(())
}
