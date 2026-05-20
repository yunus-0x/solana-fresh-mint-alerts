use crate::config;
use anyhow::Result;
use futures_util::StreamExt;
use solana_client::{
    nonblocking::pubsub_client::PubsubClient,
    rpc_config::{RpcTransactionLogsConfig, RpcTransactionLogsFilter},
};
use solana_sdk::{commitment_config::CommitmentConfig, pubkey::Pubkey};
use std::time::Duration;
use tokio::sync::mpsc;
use tracing::{error, info, warn};

#[derive(Debug, Clone)]
pub struct MintCandidate {
    pub signature: String,
    pub program: &'static str,
}

pub async fn run(
    program_id: Pubkey,
    program_label: &'static str,
    tx: mpsc::Sender<MintCandidate>,
) -> Result<()> {
    let mut backoff = Duration::from_secs(1);
    loop {
        match subscribe_once(program_id, program_label, &tx).await {
            Ok(()) => {
                warn!("[{program_label}] stream ended cleanly, reconnecting");
            }
            Err(e) => {
                error!("[{program_label}] stream error: {e:#}, reconnecting in {backoff:?}");
            }
        }
        tokio::time::sleep(backoff).await;
        backoff = (backoff * 2).min(Duration::from_secs(30));
    }
}

async fn subscribe_once(
    program_id: Pubkey,
    program_label: &'static str,
    tx: &mpsc::Sender<MintCandidate>,
) -> Result<()> {
    let client = PubsubClient::new(config::RPC_WS_URL).await?;
    let filter = RpcTransactionLogsFilter::Mentions(vec![program_id.to_string()]);
    let cfg = RpcTransactionLogsConfig {
        commitment: Some(CommitmentConfig::confirmed()),
    };

    let (mut stream, _unsub) = client.logs_subscribe(filter, cfg).await?;
    info!("[{program_label}] subscribed to {program_id}");

    while let Some(resp) = stream.next().await {
        let logs = resp.value;
        if logs.err.is_some() {
            continue;
        }
        let is_init_mint = logs.logs.iter().any(|l| {
            l.contains("Instruction: InitializeMint")
        });
        if !is_init_mint {
            continue;
        }
        let candidate = MintCandidate {
            signature: logs.signature,
            program: program_label,
        };
        if tx.send(candidate).await.is_err() {
            warn!("[{program_label}] receiver dropped, exiting");
            break;
        }
    }
    Ok(())
}
