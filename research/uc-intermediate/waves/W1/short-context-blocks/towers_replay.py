"""Thin LF-towers converted to strips, priced by an exact replay of Open's elimination (elim_replay.py).
A maximal run U = (byte c, start s, width w) is LF-exact when LF(U) = [C[c] + occ_c(s), +w) is exactly a
maximal run (same start, same width). Rules (thin = w <= 16, never p's run):
  T1: convert thin V that is the exact LF-image of a thin run AND is itself LF-exact (tower interior)
  T3: convert every thin LF-exact V (tower except its last level)
  Tw>=k: T1 restricted to width >= k
Also global LIMIT for calibration. Output: per rule the exact deltas vs Open (m, ns, N0, steps, bands, ...)."""
import sys
import json
import numpy as np
sys.path.insert(0, __file__.rsplit("/waves/", 1)[0] + "/tools")
import blocks as B
from elim_replay import replay


def tower_flags(b):
    st, ln, by = b.runs()
    n = b.n
    by64 = by.astype(np.int64)
    cnt = np.bincount(by64, weights=ln, minlength=256).astype(np.int64)
    C = np.concatenate(([0], np.cumsum(cnt)))[:256]
    # occ_c(s): rows of byte c before run start s
    occ = np.zeros(len(st), np.int64)
    acc = np.zeros(256, np.int64)
    for k, (c, w) in enumerate(zip(by.tolist(), ln.tolist())):
        occ[k] = acc[c]; acc[c] += w
    f = C[by64] + occ
    runw = np.zeros(n + 1, np.int64); runw[st] = ln
    runidx = np.full(n + 1, -1, np.int64); runidx[st] = np.arange(len(st))
    exact = runw[f] == ln                      # LF(U) is exactly a maximal run
    img = np.zeros(len(st), bool)              # V is the exact image of some run U
    img[runidx[f[exact]]] = True
    img_of_thin = np.zeros(len(st), bool)
    sel = exact & (ln <= 16)
    img_of_thin[runidx[f[sel]]] = True
    return st, ln, by, exact, img, img_of_thin


def run_rules(sset, i):
    b = B.load(i, sset)
    st, ln, by, exact, img, img_of_thin = tower_flags(b)
    runs = list(zip(by.tolist(), ln.tolist()))
    thin = ln <= 16
    pr = int(np.searchsorted(st, b.p, side="right") - 1)
    base = replay(runs, b.p, b.n)
    out = dict(sset=sset, id=i, n=b.n, base=base)
    start_to_k = {int(s): k for k, s in enumerate(st.tolist())}

    def rule(mask):
        conv = mask & thin
        conv[pr] = False
        cs = set(np.flatnonzero(conv).tolist())
        def keep_fn(pos, c, w):
            k = start_to_k.get(pos)
            return not (k is not None and k in cs)
        r = replay(runs, b.p, b.n, keep_fn)
        r["conv_runs"] = int(conv.sum()); r["conv_rows"] = int(ln[conv].sum())
        return r

    out["T1"] = rule(img_of_thin & exact)
    out["T3"] = rule(exact.copy())
    out["T1w4"] = rule(img_of_thin & exact & (ln >= 4))
    out["T1w8"] = rule(img_of_thin & exact & (ln >= 8))
    for L in (12, 8):
        out[f"LIMIT{L}"] = replay(runs, b.p, b.n, limit=L)
    return out


if __name__ == "__main__":
    sset = sys.argv[1]
    for i in [int(x) for x in sys.argv[2:]]:
        print(json.dumps(run_rules(sset, i)), flush=True)
