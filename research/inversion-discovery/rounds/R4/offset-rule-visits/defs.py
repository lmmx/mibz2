"""R4 offset-rule-visits, part 1: reconstruct R1's a0 / a1 / S_B on fresh blocks and test the rules WITHOUT the
oracle (class sets learned on other blocks).  Analysis only (sa/lcp/isa = oracles for counting).

Definitions (R1 visit-lower-bound: analysis.py containment(), analysis2.py Roff_a*, gaps2.py):
  S_A = isa[LZ77 variant-A phrase starts]  (z_A, copy-or-fresh-letter parse, R1 lz.py)
  S_B = isa[last position of each variant-B phrase] (classic copy + literal triple: the literal row)
  key_a0(row) = (byte, width) of the row's maximal L run, offset of the row in the run
  key_a1(row) = (byte, width) of runs i-1, i, i+1 (sentinel past the ends), offset in run i
  R'_a = rows whose key is in K, K = keys of S_A rows of THIS block (R1: block-tailored = oracle), plus p.
New here: K learned on OTHER blocks (no oracle on the target block): coverage of the target's S_A, |R'(K)|.

usage: python3 defs.py SPLIT_TAG ID [ID ...]   (keys of all listed blocks are pooled leave-one-out)
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/offset-rule-visits")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/visit-lower-bound")
import common as C  # noqa: E402
import lz  # noqa: E402

B = C.B
V16 = np.dtype((np.void, 16))


def keys(b):
    st, ln, by, run_of, off = C.runs_info(b)
    r = len(st)
    byx = by.astype(np.int64) + 1
    lnx = ln.astype(np.int64)
    pb = np.concatenate(([0], byx[:-1]))
    pl = np.concatenate(([0], lnx[:-1]))
    nb = np.concatenate((byx[1:], [0]))
    nl = np.concatenate((lnx[1:], [0]))
    k0a = (byx << 20) | lnx                      # per run
    k1a = (pb << 49) | (pl << 29) | (byx << 20) | lnx
    k1b = (nb << 40) | (nl << 20)
    off = off.astype(np.int64)
    K0 = np.stack([k0a[run_of], off], 1)
    K1 = np.stack([k1a[run_of], k1b[run_of] | off], 1)
    return np.ascontiguousarray(K0).view(V16).ravel(), np.ascontiguousarray(K1).view(V16).ravel(), (st, ln, by)


def main(tag, ids):
    per = {}
    for i in ids:
        t0 = time.time()
        b = B.load(i)
        out, _ = lz.parse(b)
        isa = b.isa()
        sA = out["A"][0]
        sB = out["B"][0] + out["B"][1] - 1
        SA = isa[sA]
        SB = isa[sB]
        K0, K1, (st, ln, by) = keys(b)
        mask = b.open_retained()
        m = int(mask.sum())
        rec = dict(id=i, n=b.n, m=m, r=len(st), zA=len(sA), zB=len(sB),
                   SA_in_R=int(mask[SA].sum()), SB_in_R=int(mask[SB].sum()))
        for name, K in (("a0", K0), ("a1", K1)):
            uk = np.unique(K[SA])
            Rk = np.isin(K, uk)
            Rk[b.p] = True
            rec[f"X_{name}"] = int(Rk.sum())
            rec[f"X_{name}_per_m"] = round(int(Rk.sum()) / m, 4)
            rec[f"classes_{name}"] = len(uk)
        # stepping gaps (R1 gaps2.py) for L = 16 and 128, targets A and B
        for L in (16, 128):
            mk = np.repeat(ln <= L, ln)
            mk[b.p] = True
            Rt = np.sort(b.sa[np.flatnonzero(mk)].astype(np.int64))
            for nm, tt in (("A", sA), ("B", sB)):
                j = np.searchsorted(Rt, tt, side="right") - 1
                rec[f"G{nm}{L}"] = int((tt - Rt[j]).sum())
            rec[f"V{L}"] = int(mk.sum())
        per[i] = dict(rec=rec, K0=K0, K1=K1, SA=SA, mask=mask, p=b.p)
        rec["secs"] = round(time.time() - t0, 1)
    # transfer: K learned on the other listed blocks (leave-one-out), applied to block i
    for i in ids:
        rec = per[i]["rec"]
        for name in ("a0", "a1"):
            pool = np.unique(np.concatenate([per[j][f"K{name[1]}"][per[j]["SA"]] for j in ids if j != i]))
            K = per[i][f"K{name[1]}"]
            hit = np.isin(K, pool)
            SA = per[i]["SA"]
            cov = hit[SA]
            Rk = hit.copy()
            Rk[per[i]["p"]] = True
            rec[f"loo_{name}_SA_covered"] = round(float(cov.mean()), 4)
            rec[f"loo_{name}_SA_missed"] = int((~cov).sum())
            rec[f"loo_{name}_X_per_m"] = round(int(Rk.sum()) / rec["m"], 4)
            # learning curve: pool of the first k other blocks
            others = [j for j in ids if j != i]
            curve = []
            for k in (1, 3, len(others)):
                pk = np.unique(np.concatenate([per[j][f"K{name[1]}"][per[j]["SA"]] for j in others[:k]]))
                h = np.isin(K, pk)
                curve.append((k, round(float(h[SA].mean()), 4), round(int(h.sum()) / rec["m"], 4)))
            rec[f"curve_{name}"] = curve
        rec["split"] = tag
        print(json.dumps(rec), flush=True)


if __name__ == "__main__":
    main(sys.argv[1], [int(x) for x in sys.argv[2:]])
