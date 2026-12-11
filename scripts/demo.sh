#!/usr/bin/env bash
# Reproduce the testnet run end to end (needs: stellar CLI >= 30, funded keys).
# Every call below is the one that produced the transaction hashes in README.md.
set -euo pipefail

NET=testnet
WASM=${WASM:-target/wasm32v1-none/release/agent_spend_cap.wasm}
CAR=${CAR:-CALJO5265E3TIDKCIUSZYRZP6NK7R2MML4KJQWWCMZHR6FAAQDKXL47D}
SAC=${SAC:-$(stellar contract id asset --asset native --network "$NET")}

stellar keys generate owner --network "$NET" --fund >/dev/null 2>&1 || true
stellar keys generate worker --network "$NET" --fund >/dev/null 2>&1 || true
OWNER=$(stellar keys address owner)
AGENT=$(stellar keys address worker)

echo "contract  $CAR"
echo "owner     $OWNER"
echo "agent     $AGENT"
echo "XLM SAC   $SAC"

# 1. deploy (skip if you already have $CAR)
# stellar contract deploy --wasm "$WASM" --source owner --network "$NET"

# 2. cap: 1 XLM per 24h window (17,280 ledgers)
stellar contract invoke --id "$CAR" --source owner --network "$NET" -- \
  init --admin "$OWNER" --token "$SAC" --cap 10000000 --window_ledgers 17280

# 3. fund the contract
stellar contract invoke --id "$SAC" --source owner --network "$NET" -- \
  transfer --from "$OWNER" --to "$CAR" --amount 1000000000

# 4. a spend inside the cap (writes receipt 1)
stellar contract invoke --id "$CAR" --source worker --network "$NET" -- \
  spend --agent "$AGENT" --amount 5000000 --memo "api call 1"

# 5. a spend over the cap (fails with Error(Contract, #4) = CapExceeded)
stellar contract invoke --id "$CAR" --source worker --network "$NET" -- \
  spend --agent "$AGENT" --amount 25000000 --memo "too much" || echo "refused as expected"

# 6. read state and receipt
stellar contract invoke --id "$CAR" --source owner --network "$NET" -- state
stellar contract invoke --id "$CAR" --source owner --network "$NET" -- receipt --id 1
stellar contract invoke --id "$CAR" --source owner --network "$NET" -- remaining
