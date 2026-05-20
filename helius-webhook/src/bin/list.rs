use anyhow::{anyhow, Result};
use std::env;

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    let api_key = env::var("HELIUS_API_KEY").map_err(|_| anyhow!("HELIUS_API_KEY missing"))?;
    let url = format!("https://api.helius.xyz/v0/webhooks?api-key={api_key}");
    let resp = reqwest::Client::new().get(&url).send().await?;
    let status = resp.status();
    let text = resp.text().await?;
    println!("status: {status}");
    let pretty: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|_| serde_json::Value::String(text.clone()));
    println!("{}", serde_json::to_string_pretty(&pretty)?);
    Ok(())
}
