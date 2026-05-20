mod config;
mod enricher;
mod metadata;
mod sink;
mod subscriber;
mod tg_sink;

use anyhow::Result;
use tokio::sync::mpsc;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    info!("solana fresh-mint monitor starting");

    let (cand_tx, cand_rx) = mpsc::channel(config::CHANNEL_CAPACITY);
    let (event_tx, event_rx) = mpsc::channel(config::CHANNEL_CAPACITY);
    let (stdout_tx, stdout_rx) = mpsc::channel(config::CHANNEL_CAPACITY);
    let tg_cfg = tg_sink::TelegramConfig::from_env();
    let (tg_tx, tg_rx) = mpsc::channel(config::CHANNEL_CAPACITY);

    enricher::spawn_workers(cand_rx, event_tx).await;
    tokio::spawn(sink::run(stdout_rx));
    if let Some(cfg) = tg_cfg {
        tokio::spawn(tg_sink::run(cfg, tg_rx));
    } else {
        info!("telegram disabled (TELEGRAM_BOT_TOKEN or TELEGRAM_CHAT_ID missing/empty)");
        drop(tg_tx.clone());
    }
    tokio::spawn(fanout(event_rx, stdout_tx, tg_tx));

    let token_tx = cand_tx.clone();
    tokio::spawn(async move {
        let _ = subscriber::run(config::TOKEN_PROGRAM, "spl-token", token_tx).await;
    });
    let token2022_tx = cand_tx.clone();
    tokio::spawn(async move {
        let _ = subscriber::run(config::TOKEN_2022_PROGRAM, "token-2022", token2022_tx).await;
    });
    drop(cand_tx);

    tokio::signal::ctrl_c().await?;
    info!("shutdown signal received");
    Ok(())
}

async fn fanout(
    mut rx: mpsc::Receiver<enricher::MintEvent>,
    stdout: mpsc::Sender<enricher::MintEvent>,
    tg: mpsc::Sender<enricher::MintEvent>,
) {
    while let Some(event) = rx.recv().await {
        let _ = stdout.send(event.clone()).await;
        let _ = tg.try_send(event);
    }
}
