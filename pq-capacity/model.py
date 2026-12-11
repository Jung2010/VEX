"""
E12 — Blocks vs intervals: capacity, propagation/stale, selfish mining and
on-spend models for a SHRINCS-era Bitcoin.

Measured inputs come from examples/e12_bench.rs (SHRINCS, shrincs-rs @ f6ec72b)
and schnorr_bench.txt (libsecp256k1 via coincurve 21.0.0) on AMD EPYC 9R14.
Cited inputs: Fechner et al. (ACM SAC 2022) block-propagation moments;
Eyal & Sirer (2014) selfish-mining model; Khattar et al. arXiv 2612.13694
Poisson on-spend model (P = e^{-t/T}).
"""
import json, math
import numpy as np
from statistics import NormalDist

BENCH_US = {"stateful_548": 27.331, "stateful_4619": 57.394,
            "stateless_5777": 162.877, "schnorr_64": 35.161}
SIG_BYTES = {"stateful_548": 548, "stateful_4619": 4619,
             "stateless_5777": 5777, "schnorr_64": 64}

TX = {"stateful": 298, "stateless": 1605, "taproot": 154}   # vB, 1-in/2-out
WU = {"4M (today)": 4_000_000, "8M": 8_000_000, "42M": 42_000_000}
MIXES = {"all stateful": {"stateful": 1.0},
         "all stateless": {"stateless": 1.0},
         "50/50": {"stateful": .5, "stateless": .5}}
BLOCKS_PER_YEAR_10MIN = 365.25 * 24 * 6

# propagation: lognormal fitted to Fechner et al. 2022 (median 0.454 s, mean 4.064 s)
MU = math.log(0.454)
SIG = math.sqrt(2 * math.log(4.064 / 0.454))
_x = np.concatenate([np.linspace(1e-4, 1, 20000), np.geomspace(1.001, 5000, 40000)])
_pdf = (1 / (_x * SIG * math.sqrt(2 * math.pi))) * np.exp(-((np.log(_x) - MU) ** 2) / (2 * SIG ** 2))
_pdf = _pdf / np.trapezoid(_pdf, _x)

def stale_rate(T):
    """Fraction of blocks mined on a tip that is already stale:
       1 - E[exp(-delay/T)] for exponential block arrivals."""
    return float(np.trapezoid(_pdf * (1 - np.exp(-_x / T)), _x))

def p_delay_gt(t):
    return 1 - NormalDist().cdf((math.log(t) - MU) / SIG)

def mix_per_tx_us(mix):
    return sum(w * (BENCH_US["stateless_5777"] if k == "stateless" else BENCH_US["stateful_548"])
               for k, w in mix.items())

def blocks_table():
    rows = []
    for wn, limit in WU.items():
        for mn, mix in MIXES.items():
            v = sum(w * TX[k] for k, w in mix.items())
            txs = limit / 4 / v
            nbytes = limit / 4
            rows.append({
                "weights": wn, "mix": mn, "vb_per_tx": round(v, 1),
                "txs_per_block": int(round(txs)), "txs_per_sec": round(txs / 600, 2),
                "block_MB": round(nbytes / 1e6, 2),
                "bandwidth_KBps": round(nbytes / 600 / 1e3, 1),
                "chain_growth_GB_year": round(nbytes * BLOCKS_PER_YEAR_10MIN / 1e9, 1),
                "verify_ms_per_tx": round(mix_per_tx_us(mix) / 1e3, 3),
                "validation_s_per_block": round(txs * mix_per_tx_us(mix) / 1e6, 2),
            })
    return rows

def ibd_one_year():
    out = []
    link_MBps, cores = 125.0, 4
    for mn, mix in MIXES.items():
        v = sum(w * TX[k] for k, w in mix.items())
        txs = 42_000_000 / 4 / v
        gb = (42_000_000 / 4) * BLOCKS_PER_YEAR_10MIN / 1e9
        val_s = txs * BLOCKS_PER_YEAR_10MIN * mix_per_tx_us(mix) / 1e6 / cores
        bw_s = gb * 1e9 / (link_MBps * 1e6)
        out.append({"mix": mn, "one_year_GB": round(gb, 1),
                    "bandwidth_bound_min": round(bw_s / 60, 1),
                    "validation_bound_min": round(val_s / 60, 1)})
    return out

def intervals_table():
    rows = []
    for label, T in (("10 min", 600), ("5 min", 300), ("2 min", 120), ("1 min", 60)):
        s = stale_rate(T)
        rows.append({
            "interval": label, "T_s": T,
            "stale_rate_pct": round(100 * s, 3),
            "extra_stale_blocks_year": int(round(s * 365.25 * 86400 / T)),
            "p_delay_gt_T_pct": round(100 * p_delay_gt(T), 4),
            "blockdata_GB_year_full_stateful": round(1_000_000 * (365.25 * 86400 / T) / 1e9, 1),
        })
    return rows

# ---- selfish mining, Eyal & Sirer 2014 Markov chain (states 0,1,2,...)
def selfish_revenue(alpha, gamma, N=40):
    # P[i,j]
    P = np.zeros((N + 1, N + 1))
    P[0, 1] += alpha; P[0, 0] += 1 - alpha
    P[1, 2] += alpha; P[1, 0] += 1 - alpha
    P[2, 3] += alpha; P[2, 1] += 1 - alpha
    for k in range(3, N):
        P[k, k + 1] += alpha; P[k, k - 1] += 1 - alpha
    P[N, N] += alpha; P[N, N - 1] += 1 - alpha
    # stationary distribution: solve pi P = pi
    A = (P.T - np.eye(N + 1))
    A[-1, :] = 1.0
    b = np.zeros(N + 1); b[-1] = 1.0
    pi = np.linalg.solve(A, b)
    pi = np.clip(pi, 0, None); pi /= pi.sum()
    rev = (pi[0] * alpha * 1 + pi[1] * alpha * 1 + pi[1] * (1 - alpha) * gamma +
           pi[2] * (1 - alpha) * 2)
    rev += sum(pi[k] * 1 for k in range(3, N + 1))  # k>=3: one block accepted whichever mines
    return float(rev)

THR = {}
for g in (0.0, 0.25, 0.5, 0.75, 1.0):
    lo, hi = 1e-4, 0.4999
    for _ in range(60):
        mid = (lo + hi) / 2
        THR[g] = mid
        if selfish_revenue(mid, g) > mid:
            hi = mid
        else:
            lo = mid
    THR[g] = round(hi, 3)

# ---- on-spend (arXiv 2612.13694): P_k = e^{-x} sum_{j<k} x^j/j!
def onspend(T, t, k=1):
    x = t / T
    return math.exp(-x) * sum(x ** j / math.factorial(j) for j in range(k))

def onspend_table():
    return [{"interval": lab, "T_s": T, "attack_s": t,
             "next_block_pct": round(100 * onspend(T, t, 1), 1),
             "second_block_pct": round(100 * onspend(T, t, 2), 1)}
            for lab, T in (("10 min", 600), ("5 min", 300), ("2 min", 120), ("1 min", 60))
            for t in (21, 292)]

if __name__ == "__main__":
    out = {
        "bench_us": BENCH_US,
        "us_per_byte": {k: round(BENCH_US[k] / SIG_BYTES[k], 4) for k in BENCH_US},
        "ratio_vs_schnorr_per_byte": {k: round((BENCH_US["schnorr_64"] / 64) / (BENCH_US[k] / SIG_BYTES[k]), 1)
                                      for k in ("stateful_548", "stateful_4619", "stateless_5777")},
        "post_tx_check": {"stateful": 154 + (548 - 64) / 4 + 23, "stateless": 154 + (5777 - 64) / 4 + 23},
        "propagation_fit": {"median_s": 0.454, "mean_s": 4.064, "sigma": round(SIG, 3),
                            "p95_fit_s": round(math.exp(MU + 1.645 * SIG), 2), "p95_reported_s": 15.8},
        "blocks": blocks_table(),
        "ibd_one_year_42M": ibd_one_year(),
        "intervals": intervals_table(),
        "selfish_threshold_alpha": THR,
        "onspend": onspend_table(),
    }
    print(json.dumps(out, indent=1))
