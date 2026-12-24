"""T19, recompression half: T14/T22 (observable-attached neutral and stretch recompression,
observable_recompression_check.run in 'itin' mode, best of 16 bipartitions, seed 9) on the original labels (runs of L)
and on the statically reduced labels (runs merged across each regular cut), for every block with a regular cut.
On a block without one the two label partitions are identical, so every count is identical by construction.

Also reports, per round of the original run, the number of itinerary bands that a translation band would merge
(d_itin - d_trans): the regular points of the current induced exchange that the observable keeps apart.

    python3 t19_recompression.py RUNS.txt [window:block ...] > t19_recompression.csv
"""

import contextlib, io, os, random, sys
from multiprocessing import Pool

HERE = os.path.dirname(os.path.abspath(__file__))
JOURNAL = os.path.join(HERE, "..", "..")
sys.path.insert(0, HERE)
sys.path.insert(0, JOURNAL)
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as orc
    import recompression_check as rc
from t19_bands import read_blocks, bands_of_runs


def inputs(runs):
    T, B, W, n = bands_of_runs(runs)
    perm = [0] * n
    orig = [0] * n
    for i, (t, b, w) in enumerate(zip(T, B, W)):
        perm[t : t + w] = range(b, b + w)
        orig[t : t + w] = [i] * w
    red = [0] * n
    k = 0
    for i in range(len(T)):
        if i and not (B[i - 1] + W[i - 1] == B[i]):
            k += 1
        red[T[i] : T[i] + W[i]] = [k] * W[i]
    return perm, orig, red, k + 1


def traced_run(perm, labels, policy):
    """orc.run, plus d_itin - d_trans before every round (same rng stream: the trace reads nothing random)."""
    gaps = []
    real_bands = orc.bands

    def bands(rows, f, obs):
        lab, d = real_bands(rows, f, obs)
        gaps.append(d - rc.bands_of(rows, f)[1])
        return lab, d

    orc.bands = bands
    try:
        out = orc.run(perm, labels, "itin", policy, random.Random(9))
    finally:
        orc.bands = real_bands
    return out, gaps


def one(block):
    win, blk, n, prim, r, runs = block
    perm, orig, red, d_red = inputs(runs)
    floor = orc.floor_r2(perm, orig)
    floor_red = orc.floor_r2(perm, red)
    rows = []
    for name, lab, d0, fl in (("orig", orig, r, floor), ("sred", red, d_red, floor_red)):
        for pol in ("c1", "stretch"):
            if name == "orig":
                out, gaps = traced_run(perm, lab, pol)
            else:
                out = orc.run(perm, lab, "itin", pol, random.Random(9))
                gaps = []
            D = out["D"]
            rows.append(
                [
                    win,
                    blk,
                    n,
                    name,
                    d0,
                    fl,
                    pol,
                    out["R"],
                    round(sum(D) / d0, 3),
                    round(max(D) / d0, 3),
                    out["prods"],
                    out["fb"],
                    round(min(out["mu"], default=0), 4),
                    max(gaps, default=""),
                    sum(gaps) if gaps else "",
                ]
            )
    return rows


if __name__ == "__main__":
    want = set(sys.argv[2:])
    blocks = [b for b in read_blocks(sys.argv[1]) if f"{b[0]}:{b[1]}" in want]
    print(
        "window,block,n,labels,d0,floor_r2m1,policy,R,sum_d_over_d0,max_d_over_d0,productions,fallbacks,min_mu,"
        "max_itin_minus_trans,sum_itin_minus_trans",
        flush=True,
    )
    with Pool(min(4, len(blocks))) as pool:
        for rows in pool.imap(one, blocks):
            for row in rows:
                print(",".join(map(str, row)), flush=True)
