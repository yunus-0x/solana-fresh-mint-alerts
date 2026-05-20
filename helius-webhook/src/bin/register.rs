use anyhow::{anyhow, Result};
use serde_json::json;
use std::env;

const TOKEN_PROGRAM: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
const TOKEN_2022_PROGRAM: &str = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb";

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    let api_key = env::var("HELIUS_API_KEY").map_err(|_| anyhow!("HELIUS_API_KEY missing"))?;
    let auth = env::var("WEBHOOK_AUTH_TOKEN").map_err(|_| anyhow!("WEBHOOK_AUTH_TOKEN missing"))?;
    let webhook_url = env::var("WEBHOOK_URL").map_err(|_| anyhow!("WEBHOOK_URL missing"))?;

    if webhook_url.contains("your-tunnel-host.example.com") {
        return Err(anyhow!(
            "WEBHOOK_URL still placeholder — set it to your cloudflared/ngrok URL"
        ));
    }

    let body = json!({
        "webhookURL": webhook_url,
        "transactionTypes": ["TOKEN_MINT"],
        "accountAddresses": [TOKEN_PROGRAM, TOKEN_2022_PROGRAM],
        "webhookType": "enhanced",
        "authHeader": auth,
        "txnStatus": "success"
    });

    let url = format!("https://api.helius.xyz/v0/webhooks?api-key={api_key}");
    let resp = reqwest::Client::new()
        .post(&url)
        .json(&body)
        .send()
        .await?;

    let status = resp.status();
    let text = resp.text().await?;
    println!("status: {status}");
    println!("{text}");
    if !status.is_success() {
        return Err(anyhow!("create webhook failed"));
    }
    Ok(())
}
