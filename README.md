# GhostAgent

Autonomous private AI agent operating on Miden testnet. Makes intelligent portfolio rebalancing decisions using a rule-based brain. All transactions generate real STARK proofs. The agent can decide to "do nothing" — distinguishing it from a bot.

## Architecture

- **2 wallets** — main (portfolio) + secondary (counterparty for swaps)
- **3 custom faucets** — GHOST, BTC, ETH tokens with asymmetric initial distribution
- **Brain** — drift-based rebalancing with risk management and cooldowns
- **Actions** — SWAP, P2ID transfer, escrow create/claim, mint
- **Dashboard** — Axum web server with live portfolio and history

## Quick Start

```bash
# Run with 5 ticks, 10s interval
cargo run --release -- --max-ticks 5 --interval 10

# Dashboard available at http://localhost:3000
```

## CLI Options

```
--data-dir          Data directory for wallet state (default: ./ghostagent-data)
--max-ticks         Max ticks, 0 = unlimited (default: 0)
--interval          Seconds between ticks (default: 30)
--drift-threshold   Drift threshold to trigger rebalancing (default: 0.10)
--max-trade-fraction Max fraction of holding to trade per action (default: 0.25)
--cooldown          Cooldown ticks between same-pair trades (default: 3)
--port              Dashboard HTTP port (default: 3000)
```

## Testing

```bash
# Unit tests (brain logic)
cargo test -p ghostagent-core

# E2E testnet test (requires network)
cargo test --release -- --ignored e2e_agent_5_ticks --nocapture
```
