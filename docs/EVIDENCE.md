# Evidence (testnet, 2026-12-11)

Every entry below was produced by a transaction on Stellar testnet. Nothing here
is a mock; the contract in `src/lib.rs` is the code that was deployed (wasm
6,273 bytes, built with `stellar contract build`).

| # | call | result | transaction |
|---|---|---|---|
| 1 | deploy `agent_spend_cap.wasm` | contract `CALJO5265E3TIDKCIUSZYRZP6NK7R2MML4KJQWWCMZHR6FAAQDKXL47D` | `3a4db3ad9a41c1089e2db3c1ea7aa9f088d5c8aa948be2fdd253df30a573ee63` |
| 2 | `init(admin, XLM SAC, cap=10,000,000 stroops, window=17,280 ledgers)` | ok | `c8e9735c9c3a4caee743ceb4cbf28763df8bd35313d68f8691a6032ba262ce4a` |
| 3 | SAC `transfer` 1,000,000,000 stroops (100 XLM) to the contract | ok, `TransferWithAmountOnly` | (same ledger as funding run) |
| 4 | `spend(agent, 5,000,000, "api call 1")` | receipt **1**, event `spend` | `2256079b1eaf2b74204e2673a588e8dcc1bc78fca0e8fb71efe4f688019d55cc` |
| 5 | `spend(agent, 25,000,000, …)` | refused: `HostError: Error(Contract, #4)` (`CapExceeded`) | n/a (simulation rejected) |
| 6 | `raise_cap(20,000,000)` | ok, cap now 2 XLM | `b896fadf35eee28828ece242f4f5233fd2bfb4dbede105893a3a4c98cfd79a3c` |
| 7 | `spend(agent, 6,000,000, "api call 2")` after the raise | receipt **2**, spent 11,000,000 | `439a3b244a27043186a59dc0e95fdd165960ada5c156c8df1b5479b18f035313` |

State after #7:

```json
{"admin":"GCNTYKAAABGPC45TVVXAU7DHXTA3G7Y3WZOJGBMJPK76OQILF6TXGUID",
 "cap":"20000000","receipts":2,"spent":"11000000",
 "token":"CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC",
 "window_ledgers":17280,"window_start":6194237}
```

Receipt 1:

```json
{"agent":"GCQCT7BSSQHPJWQTUAWBJV4FPRF7PHLD2GL4FTR63MAZNCCVDVHQ4CCL","amount":"5000000",
 "id":1,"ledger":6194245,"memo":"api call 1","spent_after":"5000000",
 "token":"CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC"}
```

Reproduce with `scripts/demo.sh`. The blast radius of the failure mode matters:
the over-cap spend is refused *before* any token moves, because the cap check
precedes the transfer in `spend`.
