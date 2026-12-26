"""I1 C-finality: what absolute F-coordinates the fused MTF front can know while it streams.

Since 0.5.38 (#3940) the front itself is the pass that decodes bytes, so the bucket starts
C[b] = sum_{c<b} count_c are not known before it ends. C[b] is final only once every byte c < b
has had its last L occurrence: cf[b] = max_{c<b} last(c). An LF image f = C[a] + rank_a(y), a
retained-status test R(f), a bucket cut at C[b] (the online bucket-front induction of the
streaming-induction STOP), or a literal link edges[rr(LF y)] = a | rr(y) all need C.

Per block (E0, exact, train only), at stream fractions q:
  rows_known(q)   share of F-rows lying in buckets whose both ends are final by row q*n
  bound_known(q)  share of the 256 bucket boundaries (bytes present) final by q*n
  lit_dec(q)      share of literal links (LF(y) retained) decidable by q*n:
                  max(y, LF(y), cf[L[y]]) < q*n (front has passed both rows and C[a] is final)
  lit_dec_freeC(q) the same with C granted free (oracle): max(y, LF(y)) < q*n
  any_dec(q)      share of ALL retained targets y whose source F-row LF(y) has a final
                  absolute position and has been passed: max(y, LF(y), cf[a]) < q*n
Usage: python3 cfinal.py [N|all]  (N evenly spaced train blocks; default 24)
"""
import sys
from multiprocessing import Pool

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
import blocks as B  # noqa: E402

QS = (0.25, 0.5, 0.75, 0.9, 0.99, 0.999)


def one(i):
    b = B.load(i, "x1")
    L = b.L.astype(np.int64)
    n = b.n
    cnt = np.bincount(L, minlength=256)
    pres = np.flatnonzero(cnt)
    last = np.full(256, -1, np.int64)
    # last occurrence row of each byte
    rev = n - 1 - np.unique(L[::-1], return_index=True)[1]
    last[np.unique(L)] = rev
    # cf[b]: row after which C[b] is final = max over c < b of last(c); C[0] = 0 always final (-1)
    cf = np.full(257, -1, np.int64)
    run = -1
    for c in range(256):
        cf[c] = run
        if cnt[c]:
            run = max(run, last[c])
    cf[256] = run  # = n-1 (C[256] = n trivially, but "final" needs all counts) -> use n for ends
    mask = b.open_retained()
    lf = b.lf()
    y = np.flatnonzero(mask)
    a = L[y]
    f = lf[y]
    lit = mask[f]
    out = {"id": i, "n": n, "m": int(mask.sum()), "bytes": int(len(pres)), "lit": int(lit.sum())}
    # bucket b's range known once C[b] and C[b+1] are final; C[b+1] final at cf[b+1]
    # (C[256] = n is a constant: the last bucket's end is known; its start is cf[last byte])
    endknown = np.array([cf[c + 1] if c + 1 < 256 else -1 for c in range(256)])
    tb = np.maximum(cf[:256], endknown)
    # top bucket: its end is n (constant) so known at cf[top]
    top = pres[-1]
    tb[top] = cf[top]
    for q in QS:
        t = q * n
        out[f"rows_known_{q}"] = float(cnt[tb < t].sum() / n)
        out[f"bound_known_{q}"] = float((cf[pres] < t).mean())
        tl = np.maximum(np.maximum(y, f), cf[a])
        out[f"lit_dec_{q}"] = float(((tl < t) & lit).sum() / max(lit.sum(), 1))
        out[f"lit_dec_freeC_{q}"] = float(((np.maximum(y, f) < t) & lit).sum() / max(lit.sum(), 1))
        out[f"any_dec_{q}"] = float((tl < t).mean())
    # how late is the last occurrence of the most frequent bytes
    o = np.argsort(-cnt)[:5]
    out["top5_last_frac"] = [round(float(last[c] / n), 5) for c in o]
    out["top5_bytes"] = [int(c) for c in o]
    # earliest row at which C is final for every byte above the most frequent low byte
    out["median_bound_final_frac"] = float(np.median(cf[pres]) / n)
    return out


if __name__ == "__main__":
    tr = B.split("x1")[int(sys.argv[2]) if len(sys.argv) > 2 else 0]   # W2 checker copy: split index (0 TRAIN, 1 HELD)
    arg = sys.argv[1] if len(sys.argv) > 1 else "24"
    ids = tr if arg == "all" else [tr[k] for k in np.linspace(0, len(tr) - 1, int(arg)).astype(int)]
    with Pool(1) as p:   # W2 checker copy: one process
        rows = p.map(one, ids)
    import json
    for r in rows:
        print(json.dumps(r))
    # pooled (weighted by n for rows, by lit for lit_dec, by m for any_dec)
    N = sum(r["n"] for r in rows)
    LIT = sum(r["lit"] for r in rows)
    M = sum(r["m"] for r in rows)
    print("# pooled over", len(rows), "train blocks; n", N, "m", M, "literal links", LIT)
    for q in QS:
        rk = sum(r[f"rows_known_{q}"] * r["n"] for r in rows) / N
        bk = np.mean([r[f"bound_known_{q}"] for r in rows])
        ld = sum(r[f"lit_dec_{q}"] * r["lit"] for r in rows) / LIT
        lf_ = sum(r[f"lit_dec_freeC_{q}"] * r["lit"] for r in rows) / LIT
        ad = sum(r[f"any_dec_{q}"] * r["m"] for r in rows) / M
        print(f"# q={q}: rows_known {rk:.5f}  bound_known {bk:.4f}  lit_dec {ld:.5f}  "
              f"lit_dec_freeC {lf_:.4f}  any_dec {ad:.5f}")
    print("# median over blocks of median bucket-boundary finality row / n:",
          float(np.median([r["median_bound_final_frac"] for r in rows])))
