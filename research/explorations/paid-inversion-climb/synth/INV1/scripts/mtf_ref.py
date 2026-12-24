#!/usr/bin/env python3
"""INV1 mtf: reference inverse MTF/RLE2 on the shared captures (build-free).

decode(B) -> dict with, per literal (a symbol >= 2): r (MTF index = s - 1), c (byte), tot (run rows),
and the shipped Runs records (byte << 8 | len, len <= CAP = 127) in L order, checked against B.L.
"""
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "captures"))
from load import blocks, load  # noqa: E402

CAP = 127


def decode(B, check=True):
    s = np.asarray(B.syms).astype(np.int64)
    eob = int(s[-1])
    s = s[:-1]
    in_use = eob - 1
    L = np.asarray(B.L)
    lst = sorted(set(np.unique(L).tolist()))
    assert len(lst) == in_use, (len(lst), in_use)
    lst = list(lst)
    lit = np.flatnonzero(s >= 2)
    # run length: 1 + RLE2 value of the RUNA/RUNB symbols after the literal (bijective base 2)
    K = len(lit)
    nxt = np.concatenate([lit[1:], [len(s)]])
    r = s[lit] - 1
    c = np.empty(K, np.int64)
    tot = np.empty(K, np.int64)
    # opening run (symbols before the first literal) of the initial list front
    q0 = lit[0] if K else len(s)
    v = 0
    for j in range(q0):
        v += (int(s[j]) + 1) << j
    open_len = v
    for k in range(K):
        rk = int(r[k])
        b = lst.pop(rk)
        lst.insert(0, b)
        c[k] = b
        a, e = int(lit[k]) + 1, int(nxt[k])
        v = 0
        for j in range(e - a):
            v += (int(s[a + j]) + 1) << j
        tot[k] = 1 + v
    out = {"r": r, "c": c, "tot": tot, "lit": lit, "nsym": len(s), "open_len": open_len,
           "open_byte": sorted(set(np.unique(L).tolist()))[0], "in_use": in_use}
    if check:
        parts = []
        if open_len:
            parts.append(np.full(open_len, out["open_byte"], np.uint8))
        parts.append(np.repeat(c.astype(np.uint8), tot))
        Ld = np.concatenate(parts)
        assert len(Ld) == len(L) and np.array_equal(Ld, L), "decode mismatch"
    # records (shipped Runs): each run cut at CAP
    recs_per = (tot + CAP - 1) // CAP
    out["records"] = int(recs_per.sum()) + ((open_len + CAP - 1) // CAP if open_len else 0)
    return out


if __name__ == "__main__":
    for b in blocks():
        B = load(b)
        d = decode(B)
        print(b, "n", B.n, "syms", d["nsym"], "literals", len(d["r"]), "records", d["records"],
              "open", d["open_len"], "in_use", d["in_use"])
