use crate::config::{self, LogMode};
use crate::enricher::{MintEvent, MintStatus};
use tokio::sync::mpsc;
use tracing::info;

pub async fn run(mut rx: mpsc::Receiver<MintEvent>) {
    while let Some(event) = rx.recv().await {
        let (tag, is_alert) = match &event.status {
            MintStatus::Fresh => ("FRESH_MINT", true),
            MintStatus::Launchpad { .. } => {
                if matches!(config::LOG_MODE, LogMode::AlertsOnly) {
                    continue;
                }
                ("LAUNCHPAD_MINT", false)
            }
            MintStatus::Lp { .. } => {
                if matches!(config::LOG_MODE, LogMode::AlertsOnly) {
                    continue;
                }
                ("LP_MINT", false)
            }
        };

        let tag_meta = match &event.status {
            MintStatus::Launchpad { program } => program.as_str(),
            MintStatus::Lp { program } => program.as_str(),
            _ => "",
        };

        if is_alert {
            info!(
                mint = %event.mint,
                name = %event.name.as_deref().unwrap_or("?"),
                symbol = %event.symbol.as_deref().unwrap_or("?"),
                program = %event.program,
                decimals = ?event.decimals,
                mint_authority = ?event.mint_authority,
                sig = %event.signature,
                "{tag}"
            );
        } else {
            info!(
                mint = %event.mint,
                program = %event.program,
                via = %tag_meta,
                sig = %event.signature,
                "{tag}"
            );
        }

        println!(
            "{tag} mint={} name={} symbol={} program={} decimals={} authority={} via={} sig={}",
            event.mint,
            event.name.as_deref().unwrap_or("?"),
            event.symbol.as_deref().unwrap_or("?"),
            event.program,
            event
                .decimals
                .map(|d| d.to_string())
                .unwrap_or_else(|| "?".into()),
            event.mint_authority.as_deref().unwrap_or("?"),
            if tag_meta.is_empty() { "-" } else { tag_meta },
            event.signature,
        );
    }
}
