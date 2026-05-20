# solana-fresh-mint-alerts

Watches Solana mainnet for new token mints in real time, classifies each one as **fresh / launchpad / LP**, fetches Metaplex metadata for fresh tokens, and forwards them to Telegram.

Two crates:

- **`solana-mint-monitor/`** — main pipeline. WebSocket `logsSubscribe` on SPL Token + Token-2022, worker pool that fetches the tx, classifies the mint, fetches Metaplex metadata, fans out to stdout + Telegram.
- **`helius-webhook/`** — alternate ingestion engine using Helius Enhanced Webhooks. Kept as a reference; not used in the main flow because Helius's `TOKEN_MINT` event type maps to `MintTo` (supply increase), not `InitializeMint`.

## Quick start

```bash
cd solana-mint-monitor
cp .env.example .env
# edit .env with your Telegram bot token + chat id (leave blank to disable Telegram)
cargo run --release
```

Public Solana RPC by default. Swap to a paid RPC by editing `RPC_WS_URL` / `RPC_HTTP_URL` in `src/config.rs` for higher event throughput.

## Classification

Every detected mint falls into one of three buckets, decided by which programs are invoked in the same transaction:

| Status | Trigger | Telegram? |
|---|---|---|
| `LAUNCHPAD_MINT` | Tx invokes a known launchpad (Pump.fun, Pump AMM) | no |
| `LP_MINT` | Tx invokes a known DEX (Raydium AMM v4 / CPMM / CLMM, Orca Whirlpool, Meteora DLMM / DAMM / DBC, REAL) | no |
| `FRESH_MINT` | Neither — a real new token | **yes** |

Stdout shows all three (`LogMode::All` by default). Toggle `LogMode::AlertsOnly` in `src/config.rs` to suppress launchpad/LP from stdout.

## Telegram message

Includes name, symbol, mint address, decimals, mint authority, and links to Solscan token + tx pages, plus a link to the Metaplex metadata URI when present.

## How classification stays accurate

- Launchpad/LP detection walks both outer and inner instructions of the parsed transaction; substring matching on log lines is unreliable.
- Same-tx dedup ring suppresses double-fires when a single mint hits both Token and Token-2022 subscription filters.
- Metadata fetch retries up to 3× with backoff to handle the case where `CreateMetadataAccount` lands a few slots after `InitializeMint`. If still missing, the alert ships with `name=?` rather than blocking.

## Stats

The enricher logs a snapshot every 30 seconds:

```
stats seen=N deduped=N launchpad=N lp=N fresh=N fetch_errors=N
```

`seen - deduped - launchpad - lp - fresh = silent drops` (mostly Token-2022 extension flows whose JsonParsed shape doesn't yield a decodable `initializeMint`).

## Repo layout

```
solana-fresh-mint-alerts/
├── solana-mint-monitor/     # main pipeline
│   ├── Cargo.toml
│   ├── .env.example
│   └── src/
│       ├── main.rs          # wires subscriber → enricher → fanout → sinks
│       ├── config.rs        # RPC URLs, program IDs, launchpad + LP lists, log mode
│       ├── subscriber.rs    # logsSubscribe with reconnect/backoff
│       ├── enricher.rs      # worker pool, classification, dedup, stats
│       ├── metadata.rs      # Metaplex PDA derivation + manual Borsh decode
│       ├── sink.rs          # stdout
│       └── tg_sink.rs       # Telegram (HTML, sendMessage, retry on 429/5xx)
└── helius-webhook/          # reference — Helius enhanced webhook receiver
    ├── Cargo.toml
    ├── .env.example
    ├── README.md
    └── src/bin/{receiver,register,list,delete}.rs
```

## Safety

`.env` is gitignored. Don't commit your bot token, chat id, or any RPC API key.
