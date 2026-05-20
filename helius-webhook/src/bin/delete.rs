use anyhow::{anyhow, Result};
use std::env;

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    let api_key = env::var("HELIUS_API_KEY").map_err(|_| anyhow!("HELIUS_API_KEY missing"))?;
    let id = env::args()
        .nth(1)
        .ok_or_else(|| anyhow!("usage: delete <webhookID>"))?;
    let url = format!("https://api.helius.xyz/v0/webhooks/{id}?api-key={api_key}");
    let resp = reqwest::Client::new().delete(&url).send().await?;
    let status = resp.status();
    let text = resp.text().await?;
    println!("status: {status}");
    println!("{text}");
    Ok(())
}
