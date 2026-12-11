# AGENTS.md — how to build, deploy and drive this contract

For any agent or developer picking this up cold. Every command below was run on
2026-12-11 against Stellar testnet.

## 1. Build

```bash
rustup target add wasm32v1-none      # needs Rust >= 1.84
cargo install --locked stellar-cli   # or download a release binary (>= 30)
stellar contract build              # -> target/wasm32v1-none/release/agent_spend_cap.wasm
```

`cargo build --target wasm32-unknown-unknown` does **not** work with Soroban SDK 30
(the host rejects the reference-types/multi-value features), and `cargo test` needs
about 4 GB of memory (the testutils host build is heavy). The wasm build is ~6 KB.

## 2. Deploy and initialise

```bash
stellar keys generate owner  --network testnet --fund
stellar keys generate worker --network testnet --fund
WASM=target/wasm32v1-none/release/agent_spend_cap.wasm
CAR=$(stellar contract deploy --wasm "$WASM" --source owner --network testnet | tail -1)
SAC=$(stellar contract id asset --asset native --network testnet)
stellar contract invoke --id "$CAR" --source owner --network testnet -- \
  init --admin $(stellar keys address owner) --token "$SAC" \
       --cap 10000000 --window_ledgers 17280
```

`cap` is in the token's smallest unit (stroops for XLM: 1 XLM = 10,000,000).
`window_ledgers` is the rolling window in ledgers (~5 s each): 17,280 ≈ 24 hours.

## 3. Fund and spend

```bash
stellar contract invoke --id "$SAC" --source owner --network testnet -- \
  transfer --from $(stellar keys address owner) --to "$CAR" --amount 1000000000
stellar contract invoke --id "$CAR" --source worker --network testnet -- \
  spend --agent $(stellar keys address worker) --amount 5000000 --memo "api call 1"
```

The `spend` call must be authorised by the agent address itself (`--source worker`),
so an owner key cannot spend on the agent's behalf and an agent key cannot raise the cap.

## 4. Read

```bash
stellar contract invoke --id "$CAR" --source owner --network testnet -- state
stellar contract invoke --id "$CAR" --source owner --network testnet -- receipt --id 1
stellar contract invoke --id "$CAR" --source owner --network testnet -- remaining
```

Reads are simulated transactions; nothing is signed or submitted.

## 5. Failure you should expect

- Over the cap: `HostError: Error(Contract, #4)` (`CapExceeded`) — the token transfer
  never runs, so the failure is free.
- Window expired mid-spend: the window resets to the current ledger and `spent` to 0
  before the cap check, so a spend at the boundary succeeds.
- `init` twice: `Error(Contract, #2)` (`AlreadyInitialized`).

## 6. Where things are

- `src/lib.rs` — the contract (~190 lines).
- `src/test.rs` — five host tests (see §1 on the memory requirement).
- `scripts/demo.sh` — the exact calls above, in order.
- `docs/EVIDENCE.md` — the testnet transactions produced by those calls.
- `web/index.html` — a static capture of the live state (the CLI is the live reader).
