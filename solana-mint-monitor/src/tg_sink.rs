use crate::enricher::{MintEvent, MintStatus};
use anyhow::Result;
use serde_json::json;
use std::time::Duration;
use tokio::sync::mpsc;
use tracing::{info, warn};

pub struct TelegramConfig {
    pub bot_token: String,
    pub chat_id: String,
}

impl TelegramConfig {
    pub fn from_env() -> Option<Self> {
        let bot_token = std::env::var("TELEGRAM_BOT_TOKEN").ok()?;
        let chat_id = std::env::var("TELEGRAM_CHAT_ID").ok()?;
        if bot_token.is_empty() || chat_id.is_empty() {
            return None;
        }
        Some(Self { bot_token, chat_id })
    }
}

pub async fn run(cfg: TelegramConfig, mut rx: mpsc::Receiver<MintEvent>) {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("reqwest client");
    let url = format!("https://api.telegram.org/bot{}/sendMessage", cfg.bot_token);

    info!(chat_id = %cfg.chat_id, "telegram sink ready");

    while let Some(event) = rx.recv().await {
        if !matches!(event.status, MintStatus::Fresh) {
            continue;
        }
        let text = format_message(&event);
        if let Err(e) = send(&client, &url, &cfg.chat_id, &text).await {
            warn!("telegram send failed: {e:#}");
        }
    }
}

fn format_message(e: &MintEvent) -> String {
    let auth = e.mint_authority.as_deref().unwrap_or("?");
    let decimals = e.decimals.map(|d| d.to_string()).unwrap_or_else(|| "?".into());
    let name = e.name.as_deref().unwrap_or("(no metadata)");
    let symbol = e.symbol.as_deref().unwrap_or("?");
    let header = if e.name.is_some() || e.symbol.is_some() {
        format!("<b>{} ({})</b>", html_escape(name), html_escape(symbol))
    } else {
        "<b>FRESH MINT</b> <i>(no metadata yet)</i>".to_string()
    };
    let uri_line = match e.uri.as_deref() {
        Some(u) if !u.is_empty() => format!("\n<a href=\"{}\">metadata</a>", html_escape(u)),
        _ => String::new(),
    };
    format!(
        "{header}\n\
         <b>Mint:</b> <code>{mint}</code>\n\
         <b>Program:</b> {program}\n\
         <b>Decimals:</b> {decimals}\n\
         <b>Authority:</b> <code>{auth}</code>\n\
         <a href=\"https://solscan.io/token/{mint}\">solscan</a> · \
         <a href=\"https://solscan.io/tx/{sig}\">tx</a>{uri_line}",
        mint = e.mint,
        program = e.program,
        sig = e.signature,
    )
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

async fn send(client: &reqwest::Client, url: &str, chat_id: &str, text: &str) -> Result<()> {
    let body = json!({
        "chat_id": chat_id,
        "text": text,
        "parse_mode": "HTML",
        "disable_web_page_preview": true,
    });
    let mut backoff = Duration::from_millis(500);
    for attempt in 0..4 {
        let resp = client.post(url).json(&body).send().await;
        match resp {
            Ok(r) if r.status().is_success() => return Ok(()),
            Ok(r) => {
                let status = r.status();
                let text = r.text().await.unwrap_or_default();
                if status.as_u16() == 429 || status.is_server_error() {
                    warn!(attempt, status = %status, "telegram retryable: {text}");
                    tokio::time::sleep(backoff).await;
                    backoff *= 2;
                    continue;
                }
                anyhow::bail!("telegram {status}: {text}");
            }
            Err(e) => {
                warn!(attempt, "telegram network err: {e}");
                tokio::time::sleep(backoff).await;
                backoff *= 2;
            }
        }
    }
    anyhow::bail!("telegram send gave up after retries")
}
