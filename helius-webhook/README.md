# helius-webhook

Sibling engine to `solana-mint-monitor`. Receives Helius enhanced webhooks for `TOKEN_MINT` events on the SPL Token + Token-2022 programs and dumps every event as one ndjson line to stdout and `events.ndjson`.

## Bins

- `receiver` — axum HTTP server, validates `Authorization` header, writes events
- `register` — creates the webhook on Helius
- `list` — lists current webhooks on the account
- `delete <webhookID>` — removes a webhook

## One-time setup

Edit `.env`:

```
HELIUS_API_KEY=...
WEBHOOK_AUTH_TOKEN=<random string, this becomes the Authorization header>
WEBHOOK_URL=<filled in step 3 below>
RECEIVER_BIND=0.0.0.0:4040
```

Rotate the Helius key in the dashboard if it has ever been pasted into chat or VC'd.

## Run order

**1. Start receiver locally**

```
cargo run --release --bin receiver
```

Listens on `:4040`. Tail `events.ndjson` in another terminal:

```
tail -f events.ndjson
```

**2. Expose it with cloudflared (free, no signup)**

```
brew install cloudflared
cloudflared tunnel --url http://localhost:4040
```

Cloudflared prints a URL like `https://hyphen-words-1234.trycloudflare.com`. Copy it.

(Alternative: `ngrok http 4040` if you already have ngrok.)

**3. Set `WEBHOOK_URL` in `.env`**

```
WEBHOOK_URL=https://hyphen-words-1234.trycloudflare.com/webhook
```

The path must be `/webhook`.

**4. Register the webhook with Helius**

```
cargo run --release --bin register
```

Save the returned `webhookID` — needed for delete.

**5. Watch events flow**

Every `TOKEN_MINT` tx from Helius lands in `events.ndjson` and prints to stdout.

## Manage

```
cargo run --release --bin list
cargo run --release --bin delete <webhookID>
```

## Notes

- Helius enhanced webhook payloads are arrays. The receiver splits them and writes one line per event.
- Each line is wrapped: `{"received_at_ms": <ts>, "event": <full helius payload>}`.
- Ephemeral cloudflared URLs change every restart — re-register or use a stable named tunnel.
