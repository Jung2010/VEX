# Stellar Hacks: Full Orbit — build submission draft

**Name:** agent-spend-cap
**One line:** Spend caps with on-chain receipts for autonomous agents — the limit and the audit trail live on the same ledger as the money.

**Repo:** https://github.com/Jung2010/VEX/tree/agent-spend-cap (public, MIT)
**Contract (testnet):** CALJO5265E3TIDKCIUSZYRZP6NK7R2MML4KJQWWCMZHR6FAAQDKXL47D
**Evidence page:** web/index.html in the repo (static capture, with tx links)

## Description for the form

Autonomous agents pay for APIs, compute and data, and today their spending limit lives in a vendor's
database (a prepaid key, a credit balance). The customer's only audit trail is a vendor report.

`agent-spend-cap` is a Soroban contract that moves both into one place:

- the owner sets a **cap** and a **rolling window** (in ledgers) once;
- the agent calls `spend(amount, memo)` and the contract pays it in the asset the owner chose (XLM,
  USDC, any Stellar asset) until the cap is exhausted — the refusal happens before any token moves;
- every spend writes a **receipt** (agent, amount, memo, running total, ledger) that any wallet can
  read without an API key, so a customer can audit what an agent did without trusting its logs.

Built and shipped during the hackathon window: contract, wasm, testnet deployment, live evidence,
a reproducible demo script and a dashboard capture.

## What is finished (and what is not)

- Finished: contract (`init`, `spend`, `raise_cap`, `state`, `receipt`, `remaining`), wasm build with
  `stellar contract build`, testnet deployment, five calls exercised end to end (deploy, init, fund,
  spend, over-cap refusal), state and receipt read back on chain.
- Not finished: the five host unit tests in `src/test.rs` are written but could not run on the build
  machine (the `testutils` host build exceeded 2 GB of memory at `stellar-xdr`); a machine with 4 GB
  runs `cargo test`. No front-end wallet integration yet — the dashboard is a capture, not a wallet.

## Judging notes

- **Working product:** contract id, four transaction hashes and on-chain state in the README; the
  over-cap path is a real refusal, not a claim.
- **Innovation:** the receipt is the product. Caps exist (session keys, allowance modules); receipts
  that a *customer* can read without trusting the agent do not, and they are what makes an agent
  billable.
- **Market fit:** anyone selling compute, data or API calls to agents. The buyer wants a limit and an
  audit trail in one place; the seller wants to be paid in a currency they already hold.
- **Code quality:** ~190 lines of contract, no unsafe, storage keys as symbols, one error enum,
  deterministic window arithmetic, events on every state change.

## Next steps after the hackathon

- per-agent map (one contract, many agents, per-agent caps) and admin transfer;
- receipt archival (move receipts older than N ledgers to instance storage with an explicit step);
- an x402/MPP-shaped client so an agent pays per HTTP call through the cap;
- USDC demo with a testnet issuer.
