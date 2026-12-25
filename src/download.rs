use anyhow::{Context, Result};
use std::time::Duration;

pub const ENGLISH: &str = "en-ru-uk.tzf.gz";

pub fn model(name: &str) -> Result<Vec<u8>> {
    let url = format!("https://raw.githubusercontent.com/dkaraush/tinyasr/main/models/{name}");
    let data = ureq::get(url)
        .config()
        .timeout_global(Some(Duration::from_secs(180)))
        .build()
        .call()
        .with_context(|| format!("Could not download {name}"))?
        .body_mut()
        .with_config()
        .limit(45_000_000)
        .read_to_vec()?;
    Ok(data)
}
