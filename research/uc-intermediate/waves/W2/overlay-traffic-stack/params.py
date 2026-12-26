"""Per-block structure sizes (bytes) for the overlay-traffic-stack angle.  E0: exact counts.

x1 TRAIN (ord < 117): research/cost-map/results/block-costs.tsv (the shipped construction's own counters, the ord-th
Open block via the capture manifest) + waves/W1/compressed-permutations-residency/out/qc_train.tsv (exact queue
chunks, touched queue lines).  distinct DEV (ord % 50 == 0): the exact construction replay of
waves/W1/short-context-blocks/out/replay-distinct-dev.jsonl (validated on 13 counters, 0 mismatches over 117 TRAIN
blocks) + counts computed here from the captures (Huffman symbols from the runs, queue chunks from thin[a], pages
from the 96 anchor segments of the tour, output length after RLE1).  HELD is never read (asserted).

Usage: python3 -B params.py x1 > out/params-x1-train.tsv ; python3 -B params.py distinct > out/params-distinct-dev.tsv
Columns (bytes unless noted): sset ord n S m ns N0 put_bytes B bands_short bands_long P out_bytes used_chunks
q_alloc q_touch_lines epochs rle1_runs
"""
import csv
import json
import os
import sys
from multiprocessing import Pool

import numpy as np

ROOT = "/home/user/mibz2/research/uc-intermediate"
sys.path.insert(0, ROOT + "/tools")
import blocks as B  # noqa: E402

COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"
QC = ROOT + "/waves/W1/compressed-permutations-residency/out/qc_train.tsv"
REPLAY_DEV = ROOT + "/waves/W1/short-context-blocks/out/replay-distinct-dev.jsonl"
CHUNK = 1008
N_ANCH = 96
COLS = ["sset", "ord", "n", "S", "m", "ns", "N0", "put_bytes", "B", "bands_short", "bands_long", "P", "out_bytes",
        "used_chunks", "q_alloc", "q_touch_lines", "epochs", "rle1_runs"]


def huff_syms(ln):
    """One literal a maximal run plus floor(log2 w) bijective run digits (EOB excluded, as the cost map counts)."""
    ln = np.asarray(ln, np.int64)
    return int(len(ln) + np.floor(np.log2(ln)).astype(np.int64).sum())


def queue_chunks(thin):
    """used chunks and touched 64 B lines of the front's OutQ16 (qc_census.py's formula: payload + 32 B overshoot)."""
    nch = (thin + CHUNK - 1) // CHUNK
    used = int(nch.sum())
    lines = 0
    for a in np.flatnonzero(nch):
        for j in range(int(nch[a])):
            fill = min(max(int(thin[a]) - j * CHUNK, 0), CHUNK)
            lines += (fill * 2 + 30 + 63) // 64
    return used, lines


def rle1_out(T):
    """Length after bzip2 RLE1 decoding of the block's pre-RLE1 text T, and the number of RLE1 runs."""
    T = np.asarray(T)
    n = len(T)
    same = np.concatenate(([False], T[1:] == T[:-1]))
    out, runs, i = 0, 0, 0
    # walk only where 4 equal bytes can start; elsewhere bytes copy through
    eq4 = np.flatnonzero(same[1:n - 2] & same[2:n - 1] & same[3:n]) + 0 if n >= 4 else np.array([], np.int64)
    k = 0
    while i < n:
        while k < len(eq4) and eq4[k] < i:
            k += 1
        if k == len(eq4):
            out += n - i
            break
        j = int(eq4[k])
        out += j - i                      # literal bytes before a quartet
        if j + 4 >= n + 1:
            out += n - j
            break
        out += 4
        if j + 4 < n:
            out += int(T[j + 4])           # count byte
            runs += 1
            i = j + 5
        else:
            i = j + 4
    return out, runs


def pages_from_tour(b, mask, m, root_rank):
    rows, _, _ = b.tour(mask)
    srt = np.flatnonzero(mask)
    d_of = np.full(b.n, -1, np.int64)
    d_of[srt] = np.arange(m)
    dr = d_of[np.asarray(rows, np.int64)]
    at = (root_rank + np.arange(N_ANCH) * m // N_ANCH) % m
    pos = np.empty(m, np.int64)
    pos[dr] = np.arange(m)
    ap = np.sort(pos[at])
    seg = np.diff(np.concatenate((ap, [ap[0] + m])))
    return int(((seg + 255) // 256).sum())


def one_distinct(args):
    o, rep = args
    b = B.load(o, "distinct")
    st, ln, by = b.runs()
    mask = b.open_retained()
    srt = np.flatnonzero(mask)
    m = len(srt)
    assert m == rep["m"], (o, m, rep["m"])
    thin = np.bincount(b.L[srt].astype(np.int64), minlength=256)
    used, lines = queue_chunks(thin)
    root = int(np.searchsorted(srt, b.p))
    P = pages_from_tour(b, mask, m, root)
    out, runs = rle1_out(b.T)
    return dict(sset="distinct", ord=o, n=b.n, S=huff_syms(ln), m=m, ns=rep["ns"], N0=rep["N0"],
                put_bytes=rep["tape"], B=rep["bands"], bands_short=rep["short_bands"], bands_long=rep["long_bands"],
                P=P, out_bytes=out, used_chunks=used, q_alloc=used * 2048, q_touch_lines=lines,
                epochs=(m - 1) // 65536 + 1, rle1_runs=runs)


def x1_rows():
    tr, he = B.split("x1")
    man = {r["ord"]: r["idx"] for r in B.manifest("x1")}
    bc = {int(r["block"]): r for r in csv.DictReader(open(COSTS), delimiter="\t")}
    qc = {int(r["id"]): r for r in csv.DictReader(open(QC), delimiter="\t")}
    out = []
    for o in tr:
        assert o < 117
        c, q = bc[man[o]], qc[o]
        assert int(c["m"]) == int(q["m"]) and c["is_open"] == "1"
        out.append(dict(sset="x1", ord=o, n=int(c["n"]), S=int(c["huff_syms"]), m=int(c["m"]), ns=int(c["strips"]),
                        N0=int(c["init_nodes"]), put_bytes=int(c["put_bytes"]), B=int(c["bands"]),
                        bands_short=int(c["bands_short"]), bands_long=int(c["bands_long"]), P=int(c["num_pages"]),
                        out_bytes=int(c["out_bytes"]), used_chunks=int(q["used_chunks"]),
                        q_alloc=int(q["used_chunks"]) * 2048,
                        q_touch_lines=int(round(float(q["q_touch_kib"]) * 1024 / 64)), epochs=int(q["epochs"]),
                        rle1_runs=int(c["rle1_runs"])))
    return out


def validate_x1(ids):
    """Check the capture-side formulas (S, queue, pages, RLE1 output) against the cost map on x1 TRAIN blocks."""
    rows = {r["ord"]: r for r in x1_rows()}
    for o in ids:
        assert o < 117
        b = B.load(o, "x1")
        st, ln, _ = b.runs()
        mask = b.open_retained()
        srt = np.flatnonzero(mask)
        m = len(srt)
        thin = np.bincount(b.L[srt].astype(np.int64), minlength=256)
        used, lines = queue_chunks(thin)
        root = int(np.searchsorted(srt, b.p))
        P = pages_from_tour(b, mask, m, root)
        out, runs = rle1_out(b.T)
        r = rows[o]
        print(o, "S", huff_syms(ln), r["S"], "used", used, r["used_chunks"], "lines", lines, r["q_touch_lines"],
              "P", P, r["P"], "out", out, r["out_bytes"], "rle1", runs, r["rle1_runs"], flush=True)


if __name__ == "__main__":
    sset = sys.argv[1]
    if sset == "validate":
        validate_x1([int(a) for a in sys.argv[2:]])
        sys.exit(0)
    if sset == "x1":
        res = x1_rows()
    else:
        tr, he = B.split("distinct")
        reps = {json.loads(l)["id"]: json.loads(l)["L16"] for l in open(REPLAY_DEV)}
        assert set(reps) == set(tr), "replay ids must be the DEV split"
        with Pool(int(os.environ.get("PROCS", "2"))) as p:
            res = p.map(one_distinct, [(o, reps[o]) for o in tr])
    print("\t".join(COLS))
    for r in res:
        print("\t".join(str(r[c]) for c in COLS))
