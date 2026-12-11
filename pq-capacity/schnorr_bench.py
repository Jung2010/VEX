"""BIP-340 Schnorr verification benchmark (libsecp256k1 via coincurve).
Run: python3 schnorr_bench.py
"""
import os, time, statistics
import coincurve
from coincurve import PrivateKey

sk = PrivateKey(os.urandom(32))
xonly = sk.public_key_xonly
msg = os.urandom(32)
sig = sk.sign_schnorr(msg, aux_randomness=os.urandom(32))
assert xonly.verify(sig, msg)

N = 20000
for _ in range(200):
    xonly.verify(sig, msg)
ts = []
for _ in range(5):
    t = time.perf_counter()
    for _ in range(N):
        xonly.verify(sig, msg)
    ts.append((time.perf_counter() - t) / N * 1e6)
print("schnorr_verify_us median %.3f min %.3f (n=%d x5, coincurve %s / libsecp256k1)"
      % (statistics.median(ts), min(ts), N, coincurve.__version__))
print("sig_bytes 64")
