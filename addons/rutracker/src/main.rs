//! Lists RuTracker's torrents for a title.

mod torrentio;

use std::sync::Arc;

use anyhow::{bail, Result};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
struct Title {
    imdb: String,
    /// Both are given for a series.
    season: Option<u64>,
    episode: Option<u64>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let source = Arc::new(torrentio::Torrentio::default());
    volna_addon::serve(move |method, args| {
        let source = source.clone();
        async move {
            match method.as_str() {
                "magnets" => {
                    let title: Title = volna_addon::args(args)?;
                    Ok(json!(source.find(&title.imdb, title.season.zip(title.episode)).await?))
                }
                _ => bail!("unknown method {method}"),
            }
        }
    })
    .await
}
