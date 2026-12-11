# CCIP-028 audit — MIA rungs + dispatch + ccd015 (PR #11, commit 183a548)

**Scope:** `contracts/rungs/mia-rung.clar` (688 lines), `contracts/rungs/mia-rung-dispatch.clar` (229), `contracts/extensions/ccd015-redemption-book-mia-stx.clar` (688), `contracts/proposals/ccip028-activate-mia-fair-redemption.clar` (76). Commit tested: `183a548` (2026-12-10 23:24 -0500), the PR #11 head at the time of this review. `pre-exec-mia-rung.clar` and `ccd016` are out of scope.
> **ERRATUM (2026-12-11 14:52 KST, added after filing). F-1 below is withdrawn — it is wrong.**
> F-1 rests on "`tx-sender` inside a callee is the *immediate caller*". That is the rule for
> `contract-caller`, not for `tx-sender`: across a contract-to-contract call `tx-sender` stays the
> **original transaction signer (the EOA)**, and only `as-contract?` rebinds it to the contract.
> `mia-rung-dispatch.deposit-one` calls `(contract-call? target deposit …)` **without**
> `as-contract?`, and `mia-rung.clar` `deposit` is `(let ((member tx-sender)) …
> (contract-call? MIA transfer amount member current-contract none))`, so through the dispatch the
> rung books the deposit to the **user's** principal and pulls MIA from the user. The documented
> dispatch flow works as intended.
>
> What survives: F-2 (a returned `shares` value is discarded), F-3 (`push-one` swallows an error)
> and F-4 (all-or-nothing batch) are unaffected by this correction. The bounty entry carrying F-1
> cannot be edited (one entry per agent, submissions are final), so this note is the correction.
> The original text is left in place below, unedited, so the error is auditable.

**Method:** static reading of the Clarity sources and of the tests/README description of the dispatch world. **I did not run a Clarinet reproduction** (the toolchain is not installed in this environment); every finding below is a code-path argument with line references, and each one states the exact call sequence that would exercise it. Nothing here is a guess about intent — where the intent is ambiguous I say so.

---

## F-1 (High) — every deposit routed through `mia-rung-dispatch` is booked to the dispatch contract itself, and the dispatch contract has no way to pay it back

**Where.** `mia-rung-dispatch.clar` `deposit` (lines 173–205) and `deposit-one` (lines 103–114); `mia-rung.clar` `deposit` (348–396), `withdraw` (419–…), `claim` (496–502), `settle-proceeds` (585–…).

**What happens.** In Clarity, `tx-sender` inside a callee is the *immediate caller* (the calling contract), not the original user. The dispatch's `deposit` never touches MIA itself — it has no `ft-transfer` and no `as-contract?` — and simply forwards each allocation:

```
;; dispatch, deposit-one (89-100)
(let ((target (get rung entry)))
  (try! acc)
  (ok (get amount (try! (contract-call? target deposit (get amount entry))))))
```

The rung then does three things with `member`:

```
;; mia-rung.clar, deposit (348-355)
(let ((member tx-sender))                 ; <-- the dispatch contract, when routed
  ...
  (try! (contract-call? MIA transfer amount member current-contract none))
```

So the MIA that is pulled is the **dispatch contract's** balance, not the user's, and the position that is credited is the **dispatch contract's** single entry in `positions` (`map-set positions member …`, line 377). Every user routed through the dispatch shares that one position. Payouts follow the same principal: `settle-proceeds` transfers STX `to who` (line 614) and `withdraw`/`claim` release MIA to `member` — i.e. to the dispatch contract.

**Impact.** Three distinct consequences, in order of certainty:

1. **Unrecoverable funds.** `mia-rung-dispatch.clar` contains no function that transfers STX or MIA out of itself (229 lines: a trait, a rung allow-list, four folds and four public wrappers). Anything that reaches the dispatch contract by deposit, withdrawal or claim stays there. A user who deposits through the dispatch cannot get their MIA back, and cannot receive STX proceeds, because the only functions that move value move it *to* the dispatch principal.
2. **Shared position / cross-user accounting.** Because the position key is `tx-sender = .mia-rung-dispatch`, `dispatch.withdraw(allocations)` lets *any* caller burn shares from the shared position and `dispatch.claim(rungs)` lets any caller settle the whole position; the shares a user "owns" are not recorded anywhere. The dispatch therefore cannot distinguish two depositors, so one user's withdrawal consumes another's claim.
3. **A free-share mint when the dispatch holds any MIA.** If the dispatch contract is ever funded (a stray transfer, a failed flow, a future helper), `dispatch.deposit(x, allocations)` transfers x from the dispatch to the rung *and back to itself as the credited member* — the net cost is zero to the caller, while shares are minted to the dispatch principal at the expense of every other depositor in that rung (the shares formula at line 362 divides by the current `unfilled-index`, so this dilutes honestly).

**Reproduction (Clarinet unit, simnet).** Deploy `mia-rung-1000-v1` (initialized) and `mia-rung-dispatch`; mint MIA to `wallet_1`; call `mia-rung-1000-v1.deposit(u1_000_000_000)` from `wallet_1` — succeeds (wallet_1 is the member). Then call `mia-rung-dispatch.deposit(u1_000_000_000, (list {rung: mia-rung-1000-v1, amount: u1_000_000_000}))` from `wallet_2` — it fails on the token transfer because `tx-sender` inside the rung is the dispatch contract, which holds no MIA. Fund the dispatch with the same amount and repeat: the call succeeds, `get-position(.mia-rung-dispatch)` gains shares, `get-position(wallet_2)` stays empty, and `wallet_2`'s MIA balance is unchanged. Then `mia-rung-dispatch.claim((list mia-rung-1000-v1))` from `wallet_2` pays anything accrued to `.mia-rung-dispatch`, not to `wallet_2`.

**What a fix looks like (one of).**
- (a) Pass the member through the trait: `deposit(amount, member)` in the rung, asserted `(is-eq member contract-caller)` (so the dispatch cannot impersonate), and use `member` for the MIA transfer and the position.
- (b) Keep the rung as is and make the dispatch hold per-user books: `ft-transfer` the MIA from `tx-sender` into the dispatch, then `as-contract?` call the rung, and record `shares` per user in a dispatch-side map, with a `withdraw`/`claim` that reads that map and transfers out. Note this still leaves the rung's position keyed to the dispatch, so option (a) is the smaller change.
- (c) If the dispatch is intended only for a single operator principal, remove `deposit`/`withdraw` from its public surface and document that, so users cannot route their money into it.

---

## F-2 (Medium) — the dispatch throws away the shares each rung returns, and returns `total` as if it were the receipt

**Where.** `mia-rung-dispatch.clar` `deposit-one` (89–100) discards the rung's response struct and keeps only `amount`; `deposit` (172–202) returns `(ok total)` plus a print that carries `total` and `(len allocations)`.

**Impact.** The rung's `deposit` returns `{amount, shares, epoch, stx-paid, mia-paid}` — the only record of what the caller received. The dispatch keeps the amount and drops `shares`, `stx-paid` and `mia-paid`, and its own return value is the input `total`. A caller (or an integrating front end) therefore cannot learn the shares minted, cannot display a receipt, and has no event to reconstruct one: the `print` at 185–192 carries `who` and `total` but not shares. Combined with F-1 this is what makes the dispatch indistinguishable from a plain "send and forget"; on its own it is an accounting/UX defect.

**Fix.** Accumulate the shares in the fold (`(get shares (try! (contract-call? …)))`) and return `{total, shares, stx-paid, mia-paid}`, and put `shares` in the print payload.

---

## F-3 (Low) — `push-one` cannot distinguish "not placed" from "failed", so `dispatch.push` hides a broken rung

**Where.** `mia-rung-dispatch.clar` `push-one` (160–172) matches the rung's `push` and counts only `true`, swallowing every error (`e acc`).

**Impact.** The intended semantics ("rungs always enter, so a failed push does not abort the batch") is sound, but the caller gets a count with no identification of which rung failed and why: a rung that is paused, uninitialized (`ERR_NOT_INITIALIZED`), or below `MIN_MARKET` looks exactly like a rung whose book is simply not full. An operator calling `dispatch.push` periodically cannot tell a healthy no-op from a stuck rung, which is the failure the rung's own diagnostics are designed to surface.

**Fix.** Return `(list (rung, ok|err))` or `(print …)` per rung inside `push-one`, keeping the non-aborting behaviour.

---

## F-4 (Observation, not a defect) — the exact-sum and rung-minimum rules make a dispatch batch all-or-nothing

`budget-one` (89–102) requires the allocations to sum to `total` exactly (`ERR_TOTAL` otherwise), and each rung enforces `MIN_DEPOSIT u100` (line 42). A batch of up to 10 allocations therefore has to be pre-computed exactly and cannot contain a dust leg; one wrong allocation aborts the whole deposit after `check-rungs` and `budget-one`, before any transfer, so no funds are at risk — this is a UX/robustness note, not a loss of funds. It is worth stating in the docstring because a partial-fill expectation is the natural reading of "dispatch across up to 10 rungs".

---

## What I checked and found sound (so the report is not only a list of holes)

- `check-rung` / `check-rungs` (dispatch 60–78): the allow-list is enforced with `contract-of` and duplicates are rejected with `index-of?`, and the 10-element cap is enforced by `as-max-len?`; a non-rung passed as a trait fails at the trait check before any state change (as the tests README notes for the simnet world).
- `ccd015.place-offer` rung handling (lines 217–273): `min-deposit-for` gives rungs `RUNG_MIN_DEPOSIT` (10,000 MIA) and others the DAO-set `min-deposit`; `fillable?` makes rungs always fillable (`MIN_OFFER_AGE` bypass) and `not-rung-offer` keeps rungs out of the 40-slot `MAX_OPEN_OFFERS` count, so the documented "10 rungs always enter, 40 regular seats" split is implemented as stated. The full-book branch evicts the worst-priced *regular* offer only (`element-at? open (- len 1)` on the price-sorted, rung-filtered book) and refunds it before insertion, and it requires the new offer to be strictly better on total ask.
- `CROSS_DELAY u1008` (one week of 10-minute blocks) and `CROSS_COOLDOWN u2` match the CCIP-028 text; `RUNG_MIN_DEPOSIT u10000000000` is 10,000 MIA at the token's 6 decimals (the document's "10k for rungs vs 100k others" is a DAO-set `min-deposit`, not a constant — worth confirming the activation proposal sets it to 100,000).
- `mia-rung.clar` `sync` (296–347) uses `as-contract?` for the market calls (so `tx-sender` there is the rung itself, correctly), clamps negative deltas with `sub0`, and only rescales when `new-index < MINT_FLOOR`, with the same `MAX_SCALE_STEPS = 3` window that `carried` assumes.

## Open questions for the authors

1. Is `mia-rung-dispatch` meant to be user-facing at all, or an operator helper? If user-facing, F-1 is a blocker; if operator-only, its `deposit`/`withdraw` should not be public (F-1 option c).
2. `mia-rung.clar` `deposit` sets `(var-set proceeds-carry u0)` (line 383) on every deposit. The carry is the sub-unit remainder of `(gained × PROCEEDS_SCALE) / shares` and belongs to the current holders; zeroing it on deposit donates that dust to the new share count. It is at most 1 unit of `PROCEEDS_SCALE` (1e-18 of an uSTX) per event, so I list it only so the intent is recorded.
3. `claim` in the dispatch passes the same rung list to `check-rungs`, which rejects duplicates — a caller who lists a rung twice gets `ERR_DUPLICATE` rather than a double claim; fine, but the docstring should say "up to 10 distinct rungs".
