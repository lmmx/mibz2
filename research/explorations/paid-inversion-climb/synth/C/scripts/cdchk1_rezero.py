#!/usr/bin/env python3
"""cdchk1_rezero.py (checker of CD1 claim-dead-wx, synth/C/feed-feed-scratch-residency.md): how much of the page
tape does the SHIPPED record() already zero-fill just before the chase, at 4 and at 10 workers?

Why: CD1's X part claims the tape only on blocks whose record() did not re-zero it (inventor's S_RZ = 186/233, a
4-worker VM count from L278), yet its ceiling credits the whole chase CPI-type excess (4.80 ms x1). On re-zeroed
blocks the tape is already zero-filled by a 278 KB memset (glibc memset at >= 2 KiB is rep stosb on ERMS parts) in
the same reuse window, so the claim cannot relieve them. This script estimates the share at ten workers.

Model (MODEL, not measurement; evidence class UNKNOWN as a share): the shipped pool replay of the checker script
om1chk_pool.py (Sim, shipped policy, condvar, Buffer bound at take(), LIFO free list; independent of the inventor's
code), on Wikidata x4 = 4 x the 431 x1 blocks of research/cost-map/results/block-costs.tsv. Buffer `pre` length
rules from the pinned source (/home/user/scratch/pic/base/src, 10ffe9de12b6):
  - an Open block (Program path, placed/contiguous.rs:150-162) calls record() (out_tail_tour/program.rs:113-120):
    bytes = (m/256 + N + 2) * 512 with N = 96; if pre.len() < bytes it zero-fills [pre.len(), bytes); the length
    then stays max(pre.len(), bytes);
  - a non-Open block (every one is a runt here) inverts into `pre`, whose length becomes its n (L278: "a runt
    decoded into a buffer truncates the page tape");
  - a new Buffer starts with pre.len() = 0.
Zeroed share = sum over Open blocks of zero-filled tape bytes / sum of tape bytes.

    python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/cdchk1_rezero.py
"""
import csv
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from om1chk_pool import Sim, load_blocks  # noqa: E402  (checker code, not the inventor's)

REPO = os.path.abspath(os.path.join(HERE, *[".."] * 6))
COST = os.path.join(REPO, "research/cost-map/results/block-costs.tsv")


def tape_bytes(m):
    return (m // 256 + 96 + 2) * 512


def run(workers, window, copies=4):
    cost = list(csv.DictReader(open(COST), delimiter="\t"))
    B = load_blocks()
    assert len(B) == len(cost) == 431
    seq = [g for _ in range(copies) for g in B]
    meta = [r for _ in range(copies) for r in cost]
    s = Sim(seq, workers, window, ("shipped",), late=False)
    jobs, mk, busy = s.run()
    plans = sorted((j for j in jobs if j["kind"] == "P"), key=lambda j: (j["t0"], j["i"]))
    pre = {}
    tot = zer = 0
    full = part = none = fresh = 0
    for j in plans:
        r = meta[j["i"]]
        b = j["buf"]
        cur = pre.get(b)
        if r["is_open"] == "1":
            need = tape_bytes(int(r["m"]))
            have = 0 if cur is None else cur
            z = max(0, need - have)
            tot += need
            zer += z
            if cur is None:
                fresh += 1
            if z >= 0.9 * need:
                full += 1
            elif z > 0:
                part += 1
            else:
                none += 1
            pre[b] = max(have, need)
        else:
            pre[b] = int(r["n"])
    n_open = full + part + none
    return dict(workers=workers, window=window, buffers=s.nbuf, open_blocks=n_open,
                rezero_full=full, rezero_partial=part, rezero_none=none, fresh_buffer=fresh,
                share_full=round(full / n_open, 4), zeroed_byte_share=round(zer / tot, 4),
                makespan_ms=round(mk / 1e3, 2))


def main():
    out = {}
    for w, win in ((4, 16), (10, 40)):
        r = run(w, win)
        out[f"w{w}"] = r
        print(f"workers {w:2d} window {win}: Buffers {r['buffers']}, Open {r['open_blocks']}: full re-zero "
              f"{r['rezero_full']} ({r['share_full']:.3f}), partial {r['rezero_partial']}, none {r['rezero_none']} "
              f"(fresh Buffers {r['fresh_buffer']}); zeroed share of tape bytes {r['zeroed_byte_share']:.3f}")
    print("L278 (VM, 4 workers, measured by counting): 186 of 233 x1 blocks = 0.798")
    os.makedirs(os.path.join(HERE, "out"), exist_ok=True)
    json.dump(out, open(os.path.join(HERE, "out/cdchk1_rezero.json"), "w"), indent=1)


if __name__ == "__main__":
    main()
