use crate::config;
use crate::subscriber::MintCandidate;
use anyhow::Result;
use solana_client::{nonblocking::rpc_client::RpcClient, rpc_config::RpcTransactionConfig};
use solana_sdk::{commitment_config::CommitmentConfig, signature::Signature};
use solana_transaction_status::{
    option_serializer::OptionSerializer, EncodedTransaction, UiInstruction, UiMessage,
    UiParsedInstruction, UiTransactionEncoding,
};
use std::{
    collections::{HashSet, VecDeque},
    str::FromStr,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::sync::{mpsc, Mutex};
use tracing::{debug, info, warn};

#[derive(Debug, Clone)]
pub enum MintStatus {
    Fresh,
    Launchpad { program: String },
    Lp { program: String },
}

#[derive(Debug, Clone)]
pub struct MintEvent {
    pub mint: String,
    pub signature: String,
    pub program: &'static str,
    pub decimals: Option<u8>,
    pub mint_authority: Option<String>,
    pub status: MintStatus,
    pub name: Option<String>,
    pub symbol: Option<String>,
    pub uri: Option<String>,
}

pub async fn spawn_workers(
    rx: mpsc::Receiver<MintCandidate>,
    event_tx: mpsc::Sender<MintEvent>,
) {
    let rpc = Arc::new(RpcClient::new_with_commitment(
        config::RPC_HTTP_URL.to_string(),
        CommitmentConfig::confirmed(),
    ));
    let rx = Arc::new(Mutex::new(rx));
    let dedup = Arc::new(Mutex::new(Dedup::new(2048)));
    let stats = Arc::new(Stats::default());

    {
        let stats = stats.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(30)).await;
                stats.log_snapshot();
            }
        });
    }

    for worker_id in 0..config::WORKER_COUNT {
        let rx = rx.clone();
        let rpc = rpc.clone();
        let event_tx = event_tx.clone();
        let dedup = dedup.clone();
        let stats = stats.clone();
        tokio::spawn(async move {
            worker_loop(worker_id, rx, rpc, event_tx, dedup, stats).await;
        });
    }
}

#[derive(Default)]
struct Stats {
    seen: AtomicU64,
    deduped: AtomicU64,
    launchpad: AtomicU64,
    lp: AtomicU64,
    fresh: AtomicU64,
    fetch_errors: AtomicU64,
}

impl Stats {
    fn log_snapshot(&self) {
        info!(
            seen = self.seen.load(Ordering::Relaxed),
            deduped = self.deduped.load(Ordering::Relaxed),
            launchpad = self.launchpad.load(Ordering::Relaxed),
            lp = self.lp.load(Ordering::Relaxed),
            fresh = self.fresh.load(Ordering::Relaxed),
            fetch_errors = self.fetch_errors.load(Ordering::Relaxed),
            "stats"
        );
    }
}

struct Dedup {
    set: HashSet<String>,
    queue: VecDeque<String>,
    cap: usize,
}

impl Dedup {
    fn new(cap: usize) -> Self {
        Self {
            set: HashSet::with_capacity(cap),
            queue: VecDeque::with_capacity(cap),
            cap,
        }
    }
    fn insert(&mut self, key: String) -> bool {
        if !self.set.insert(key.clone()) {
            return false;
        }
        self.queue.push_back(key);
        if self.queue.len() > self.cap {
            if let Some(old) = self.queue.pop_front() {
                self.set.remove(&old);
            }
        }
        true
    }
}

async fn worker_loop(
    id: usize,
    rx: Arc<Mutex<mpsc::Receiver<MintCandidate>>>,
    rpc: Arc<RpcClient>,
    event_tx: mpsc::Sender<MintEvent>,
    dedup: Arc<Mutex<Dedup>>,
    stats: Arc<Stats>,
) {
    loop {
        let candidate = {
            let mut guard = rx.lock().await;
            guard.recv().await
        };
        let Some(candidate) = candidate else {
            debug!("worker {id} exiting (channel closed)");
            return;
        };

        stats.seen.fetch_add(1, Ordering::Relaxed);

        {
            let mut d = dedup.lock().await;
            if !d.insert(candidate.signature.clone()) {
                stats.deduped.fetch_add(1, Ordering::Relaxed);
                continue;
            }
        }

        match enrich(&rpc, &candidate).await {
            Ok(Some(event)) => {
                match &event.status {
                    MintStatus::Fresh => {
                        stats.fresh.fetch_add(1, Ordering::Relaxed);
                    }
                    MintStatus::Launchpad { .. } => {
                        stats.launchpad.fetch_add(1, Ordering::Relaxed);
                    }
                    MintStatus::Lp { .. } => {
                        stats.lp.fetch_add(1, Ordering::Relaxed);
                    }
                }
                if event_tx.send(event).await.is_err() {
                    return;
                }
            }
            Ok(None) => {}
            Err(e) => {
                stats.fetch_errors.fetch_add(1, Ordering::Relaxed);
                warn!("worker {id} enrich error for {}: {e:#}", candidate.signature);
            }
        }

        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}

async fn enrich(
    rpc: &RpcClient,
    candidate: &MintCandidate,
) -> Result<Option<MintEvent>> {
    let sig = Signature::from_str(&candidate.signature)?;
    let cfg = RpcTransactionConfig {
        encoding: Some(UiTransactionEncoding::JsonParsed),
        commitment: Some(CommitmentConfig::confirmed()),
        max_supported_transaction_version: Some(0),
    };

    let tx = match rpc.get_transaction_with_config(&sig, cfg).await {
        Ok(t) => t,
        Err(e) => {
            debug!("get_transaction failed for {sig}: {e}");
            return Ok(None);
        }
    };

    let EncodedTransaction::Json(ui_tx) = tx.transaction.transaction else {
        return Ok(None);
    };
    let UiMessage::Parsed(msg) = ui_tx.message else {
        return Ok(None);
    };

    let mut programs_invoked: HashSet<String> = HashSet::new();
    let mut mint_info: Option<(String, Option<u8>, Option<String>)> = None;

    for ix in &msg.instructions {
        collect_program_and_mint(ix, &mut programs_invoked, &mut mint_info);
    }
    if let Some(meta) = tx.transaction.meta.as_ref() {
        if let OptionSerializer::Some(inner_groups) = &meta.inner_instructions {
            for group in inner_groups {
                for ix in &group.instructions {
                    collect_program_and_mint(ix, &mut programs_invoked, &mut mint_info);
                }
            }
        }
    }

    let Some((mint, decimals, mint_authority)) = mint_info else {
        return Ok(None);
    };

    let status = if let Some(lp) = config::LAUNCHPAD_PROGRAMS
        .iter()
        .find(|p| programs_invoked.contains(&p.to_string()))
    {
        MintStatus::Launchpad {
            program: lp.to_string(),
        }
    } else if let Some(dex) = config::LP_PROGRAMS
        .iter()
        .find(|p| programs_invoked.contains(&p.to_string()))
    {
        MintStatus::Lp {
            program: dex.to_string(),
        }
    } else {
        MintStatus::Fresh
    };

    let (name, symbol, uri) = if matches!(status, MintStatus::Fresh) {
        match crate::metadata::fetch(rpc, &mint).await {
            Ok(Some(m)) => (m.name, m.symbol, m.uri),
            _ => (None, None, None),
        }
    } else {
        (None, None, None)
    };

    Ok(Some(MintEvent {
        mint,
        signature: candidate.signature.clone(),
        program: candidate.program,
        decimals,
        mint_authority,
        status,
        name,
        symbol,
        uri,
    }))
}

fn collect_program_and_mint(
    ix: &UiInstruction,
    programs: &mut HashSet<String>,
    mint_info: &mut Option<(String, Option<u8>, Option<String>)>,
) {
    match ix {
        UiInstruction::Parsed(UiParsedInstruction::Parsed(p)) => {
            programs.insert(p.program_id.clone());
            if mint_info.is_none() {
                if let Some(obj) = p.parsed.as_object() {
                    let ix_type = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    if ix_type == "initializeMint" || ix_type == "initializeMint2" {
                        if let Some(info) = obj.get("info").and_then(|v| v.as_object()) {
                            let mint = info
                                .get("mint")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string());
                            let decimals =
                                info.get("decimals").and_then(|v| v.as_u64()).map(|d| d as u8);
                            let authority = info
                                .get("mintAuthority")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string());
                            if let Some(m) = mint {
                                *mint_info = Some((m, decimals, authority));
                            }
                        }
                    }
                }
            }
        }
        UiInstruction::Parsed(UiParsedInstruction::PartiallyDecoded(p)) => {
            programs.insert(p.program_id.clone());
        }
        UiInstruction::Compiled(_) => {}
    }
}
