use anyhow::Result;
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use serde_json::Value;
use std::{
    env,
    sync::Arc,
};
use tokio::{
    fs::OpenOptions,
    io::AsyncWriteExt,
    sync::Mutex,
};
use tracing::{error, info, warn};
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
struct AppState {
    auth_token: String,
    file: Arc<Mutex<tokio::fs::File>>,
    counter: Arc<std::sync::atomic::AtomicU64>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();

    let auth_token = env::var("WEBHOOK_AUTH_TOKEN")
        .map_err(|_| anyhow::anyhow!("WEBHOOK_AUTH_TOKEN missing in .env"))?;
    let bind = env::var("RECEIVER_BIND").unwrap_or_else(|_| "0.0.0.0:4040".into());

    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open("events.ndjson")
        .await?;

    let state = AppState {
        auth_token,
        file: Arc::new(Mutex::new(file)),
        counter: Arc::new(std::sync::atomic::AtomicU64::new(0)),
    };

    let app = Router::new()
        .route("/webhook", post(handle_webhook))
        .route("/health", get(|| async { "ok" }))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&bind).await?;
    info!("receiver listening on http://{bind}/webhook");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn handle_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> StatusCode {
    let provided = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if provided != state.auth_token {
        warn!("rejected delivery: bad authorization header");
        return StatusCode::UNAUTHORIZED;
    }

    let events: Vec<Value> = match body {
        Value::Array(a) => a,
        other => vec![other],
    };

    let count = events.len() as u64;
    let total = state
        .counter
        .fetch_add(count, std::sync::atomic::Ordering::Relaxed)
        + count;

    let mut file = state.file.lock().await;
    for event in &events {
        log_event(event);
        match serde_json::to_string(event) {
            Ok(s) => {
                if let Err(e) = file.write_all(s.as_bytes()).await {
                    error!("write failed: {e}");
                }
                if let Err(e) = file.write_all(b"\n").await {
                    error!("write failed: {e}");
                }
            }
            Err(e) => error!("serialize failed: {e}"),
        }
    }
    let _ = file.flush().await;
    info!(batch = count, total = total, "delivery");

    StatusCode::OK
}

fn log_event(event: &Value) {
    let signature = event.get("signature").and_then(|v| v.as_str()).unwrap_or("?");
    let source = event.get("source").and_then(|v| v.as_str()).unwrap_or("?");
    let kind = event.get("type").and_then(|v| v.as_str()).unwrap_or("?");
    let fee_payer = event.get("feePayer").and_then(|v| v.as_str()).unwrap_or("?");
    let slot = event.get("slot").and_then(|v| v.as_u64()).unwrap_or(0);
    let description = event
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let mints = collect_mints(event);
    let mint_field = if mints.is_empty() {
        "?".to_string()
    } else {
        mints.join(",")
    };

    println!(
        "MINT mint={mint_field} type={kind} source={source} slot={slot} fee_payer={fee_payer} sig={signature} desc=\"{description}\""
    );
}

fn collect_mints(event: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

    if let Some(arr) = event.get("tokenTransfers").and_then(|v| v.as_array()) {
        for t in arr {
            if let Some(m) = t.get("mint").and_then(|v| v.as_str()) {
                if seen.insert(m.to_string()) {
                    out.push(m.to_string());
                }
            }
        }
    }
    if let Some(arr) = event.get("accountData").and_then(|v| v.as_array()) {
        for a in arr {
            if let Some(changes) = a.get("tokenBalanceChanges").and_then(|v| v.as_array()) {
                for c in changes {
                    if let Some(m) = c.get("mint").and_then(|v| v.as_str()) {
                        if seen.insert(m.to_string()) {
                            out.push(m.to_string());
                        }
                    }
                }
            }
        }
    }
    out
}
