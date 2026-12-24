#!/usr/bin/env python3
"""wire_alias.py (paid-inversion-climb, INV1 cell `wiring`, candidate W2): how much of the Links tail that
the wiring is first to touch in a block can be placed over the block's dead Syms + Runs scratch.

Per block, from the shared captures and bands_census.shipped (arena node count):
  * hot = hdr + arena words the construction touched this block, 4ns + (STRIDE 4 + RULE 4)(nodes + 1)
    u32 (endpoint.rs:35,84; out_scratch_flat.rs:487-520); Pass 1 writes only the strips, 12 B a strip
    (20 B with the retained-ranks header), before its refusal decision;
  * tail = Links bytes [4 hot, 4 m), last touched by the previous block's chase in the shipped layout;
  * dead = Syms (1 B a symbol, SymBuf.bytes) + Runs (2 B a run record, Runs.runs: Vec<u16>; the record
    count is the run count of L, a derived stand-in) bytes, dead once Pass 1 has not refused;
  * for a fixed offset X (KiB) of the dead region inside the edges allocation: the covered tail bytes
    (overlap of [X, X + dead) with the tail), and whether X clears Pass 1's strips (X >= 20 ns).

    python3 wire_alias.py
"""
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from bands_census import shipped  # noqa: E402

INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

XS = (128, 192, 256, 320)


def one(b):
    B = load(b)
    L = np.asarray(B.L)
    m = int(np.asarray(B.thin).sum())
    sh = shipped(B)
    ns = sh["ns"]
    hot = 4 * ns + 8 * (sh["init_nodes"] + 1)
    runs = 1 + int((L[1:] != L[:-1]).sum())
    nsym = int(B.meta["nsym"])
    dead = nsym + 2 * runs
    t0, t1 = 4 * hot, 4 * m
    tail = max(0, t1 - t0)
    cov = {}
    for x in XS:
        X = x * 1024
        lo, hi = max(t0, X), min(t1, X + dead)
        cov[x] = max(0, hi - lo)
    safe = {x: x * 1024 >= 20 * ns for x in XS}
    return dict(tag=f"{b[0]}-b{b[1]}", m=m, ns=ns, hot_kb=round(4 * hot / 1024, 1),
                links_kb=round(4 * m / 1024, 1), tail_kb=round(tail / 1024, 1), syms_kb=round(nsym / 1024, 1),
                runs_kb=round(2 * runs / 1024, 1), tail=tail, dead=dead,
                **{f"cov{x}": cov[x] for x in XS}, **{f"safe{x}": int(safe[x]) for x in XS})


def main():
    tot = {}
    for b in blocks():
        r = one(b)
        print(" ".join(f"{k}={v}" for k, v in r.items()), flush=True)
        t = tot.setdefault(r["tag"][:2], {})
        for k in ("m", "tail", "dead", *[f"cov{x}" for x in XS], *[f"safe{x}" for x in XS]):
            t[k] = t.get(k, 0) + r[k]
        t["blocks"] = t.get("blocks", 0) + 1
    for tag, t in tot.items():
        print("TOTAL", tag, " ".join(f"{k}={v}" for k, v in t.items()))
        print("RATIO", tag, "tail_per_links=%.4f dead_per_tail=%.4f " % (t["tail"] / (4 * t["m"]), t["dead"] / t["tail"])
              + " ".join(f"cov{x}=%.4f" % (t[f"cov{x}"] / t["tail"]) for x in XS))


if __name__ == "__main__":
    main()
