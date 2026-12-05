//! The `embed:get` command.

use laravel::console::{Console, command};
use laravel::container::Inject;

use crate::Embed;

/// Show the information Embed extracts from a URL.
#[command("embed:get")]
pub async fn get(
    /// The URL of the page.
    url: String,
    /// Print every property as JSON.
    #[arg(long)]
    json: bool,
    console: &mut Console,
    embed: Inject<Embed>,
) -> laravel::Result<()> {
    let info = embed.get(&url).await?;

    if json {
        console.line(serde_json::to_string_pretty(&info).map_err(|error| laravel::Error::msg(error.to_string()))?);
        return Ok(());
    }

    let text = |value: Option<&str>| value.unwrap_or("-").to_owned();
    let link = |value: Option<&url::Url>| value.map_or_else(|| "-".to_owned(), url::Url::to_string);

    console.line(format!("Title:         {}", text(info.title())));
    console.line(format!("Description:   {}", text(info.description())));
    console.line(format!("URL:           {}", info.url()));
    console.line(format!("Image:         {}", link(info.image())));
    console.line(format!("Author:        {}", text(info.author_name())));
    console.line(format!(
        "Provider:      {} ({})",
        info.provider_name(),
        info.provider_url()
    ));
    console.line(format!(
        "Published:     {}",
        info.published_time()
            .map_or_else(|| "-".to_owned(), crate::extractor::format_time)
    ));
    console.line(format!(
        "Code:          {}",
        info.code().map_or_else(|| "-".to_owned(), |code| code.html.clone())
    ));

    console.success("Done.");

    Ok(())
}
