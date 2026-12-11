# agent-spend-cap — spend caps with receipts for autonomous agents on Stellar

An owner funds a budget on-chain and authorises an agent to spend inside it. Every
spend writes a **receipt** (who, how much, running total, ledger) that anyone can
read, so a customer can audit what an agent did without trusting the agent's logs.
The limit is enforced by the contract, not by the agent's code.

- **Network:** Stellar testnet
- **Contract:** `CALJO5265E3TIDKCIUSZYRZP6NK7R2MML4KJQWWCMZHR6FAAQDKXL47D`
- **Explorer:** https://lab.stellar.org/r/testnet/contract/CALJO5265E3TIDKCIUSZYRZP6NK7R2MML4KJQWWCMZHR6FAAQDKXL47D

## Live dashboard

`web/index.html` reads `state()` from the deployed contract through `soroban-testnet.stellar.org`
(no key, no signing) and renders cap / spent / remaining / receipts. Open it locally with any static
server, or view the hosted copy. It is the same query the CLI makes with `stellar contract invoke --
state`.

## What runs today (testnet, 2026-12-11)

| step | transaction |
|---|---|
| deploy | https://stellar.expert/explorer/testnet/tx/3a4db3ad9a41c1089e2db3c1ea7aa9f088d5c8aa948be2fdd253df30a573ee63 |
| `init(admin, token, cap=1 XLM, window=17,280 ledgers)` | https://stellar.expert/explorer/testnet/tx/c8e9735c9c3a4caee743ceb4cbf28763df8bd35313d68f8691a6032ba262ce4a |
| fund the contract (100 XLM) | SAC transfer from `GCNTYKA…GUID` to the contract |
| `spend(agent, 0.5 XLM, "api call 1")` → receipt 1 | https://stellar.expert/explorer/testnet/tx/2256079b1eaf2b74204e2673a588e8dcc1bc78fca0e8fb71efe4f688019d55cc |
| `spend(agent, 2.5 XLM, …)` over the 1 XLM cap | refused: `HostError: Error(Contract, #4)` (`CapExceeded`) |

Live state after those calls:

```json
{"admin":"GCNTYKAAABGPC45TVVXAU7DHXTA3G7Y3WZOJGBMJPK76OQILF6TXGUID",
 "cap":"10000000","receipts":1,"spent":"5000000",
 "token":"CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC",
 "window_ledgers":17280,"window_start":6194237}

{"agent":"GCQCT7BSSQHPJWQTUAWBJV4FPRF7PHLD2GL4FTR63MAZNCCVDVHQ4CCL","amount":"5000000",
 "id":1,"ledger":6194245,"memo":"api call 1","spent_after":"5000000",
 "token":"CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"}
```

## Why this exists

Autonomous agents now pay for APIs, compute and data. The usual control is a
prepaid API key or a credit balance held by a vendor: the agent's limit lives in
someone else's database, and the customer's only audit trail is a vendor report.
This contract moves both into one place: the **cap** and the **receipts** are on
the same ledger as the money, in the token the customer already uses (XLM, USDC,
any Stellar asset), and any wallet or dashboard can read them without an API key.

## Functions

| function | who calls it | what it does |
|---|---|---|
| `init(admin, token, cap, window_ledgers)` | admin, once | sets the cap and the rolling window |
| `spend(agent, amount, memo)` | the agent | pays `amount` to the agent, writes a receipt, fails when the cap or window is exhausted |
| `raise_cap(new_cap)` | admin | tops the cap up (e.g. after a renewal payment) |
| `state()` | anyone | admin, token, cap, window, spent, receipt count |
| `receipt(id)` | anyone | one receipt |
| `remaining()` | anyone | cap − spent |

Rolling windows are measured in ledgers (~5 s each): 17,280 ledgers ≈ 24 hours.

## How to run

Prerequisites: Rust ≥ 1.84 with `wasm32v1-none`, and `stellar` CLI ≥ 30.

```bash
# build
stellar contract build

# deploy to testnet (creates and funds a key the first time)
stellar keys generate me --network testnet --fund
stellar contract deploy \
  --wasm target/wasm32v1-none/release/agent_spend_cap.wasm \
  --source me --network testnet

# set a 1 XLM cap with a one-day window, then spend 0.5 XLM
stellar contract invoke --id <CONTRACT_ID> --source me --network testnet -- \
  init --admin $(stellar keys address me) --token <SAC_ADDRESS> \
       --cap 10000000 --window_ledgers 17280
stellar contract invoke --id <CONTRACT_ID> --source worker --network testnet -- \
  spend --agent $(stellar keys address worker) --amount 5000000 --memo "api call 1"
```

`<SAC_ADDRESS>` is the Stellar Asset Contract of the token you want to use
(`stellar contract id asset --asset native --network testnet` for XLM).

## Tests

`src/test.rs` holds five host tests (spend within cap, over-cap refusal, window
roll-over, receipt storage, double-init refusal). They need the `testutils`
feature, whose host build pulled **more memory than this 2 GB build machine
had** (`rustc-LLVM ERROR: out of memory` on `stellar-xdr`); the wasm build and
every testnet call above succeeded. Run them on a machine with ≥4 GB:

```bash
cargo test        # 5 tests
```

This is the honest state: the contract is deployed and exercised end to end on
testnet, and the unit tests are written but unexecuted here.

## Not done / known limits

- One agent per contract instance; a multi-agent version needs a per-agent map.
- No expiry of old receipts (persistent entries live forever); a production
  version would move old receipts to instance storage with an explicit archive
  step.
- `raise_cap` cannot lower the cap below `spent`; it returns `AmountNotPositive`
  rather than a dedicated error.
- No admin transfer.

## Licence

MIT.
