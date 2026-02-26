# Miden Ecosystem Research

## ZoroSwap
- Uses standard SWAP notes for token exchange
- Integration feasible — standard `SwapTransactionData` + `NoteTag` discovery
- No known public faucet IDs for their tokens
- Would need their faucet account IDs to create matching assets

## Spark DEX
- Documented order book DEX on Miden
- No public testnet deployment found as of research date
- Would use custom note scripts for limit orders

## Dome
- Privacy-focused DeFi protocol
- Early stage, no public deployment

## Faucet Infrastructure
- Miden testnet faucet API: `https://faucet-api-testnet-miden.eu-central-8.gateway.fm`
- Miden testnet faucet UI: `https://faucet.testnet.miden.io`
- PoW challenge: GET `/pow` → solve SHA-256(challenge || nonce_be) < target → POST `/get_tokens`
- Custom faucets: deploy `BasicFungibleFaucet` with `AccountBuilder`

## Decision: Self-Contained Agent
Since no external DEX has publicly available faucet IDs for testnet integration, GhostAgent operates self-contained:
- Deploys its own 3 faucets (GHOST, BTC, ETH)
- Mints tokens to its own 2 wallets
- Executes real SWAP notes between its wallets
- All STARK proofs are real and submitted to testnet
