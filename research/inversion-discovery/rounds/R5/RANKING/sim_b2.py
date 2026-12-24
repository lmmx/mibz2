#!/usr/bin/env python3
"""Residency of the B2 first-visit select stream (parse-vs-ranks frame R) vs Open's chase stream.

B2 (R5 parse-vs-ranks, Lean core): in any one-sided gap-arithmetic copy decoder the first visit to each maximal
L-run is a crossing for every side/source, i.e. needs a select into a per-run table. min_sigma c_sigma(q) = 1 iff q
is a first visit, so the first-visit stream (time order) is the minimal select stream of every parse.

We simulate a 64 B-line set-associative LRU on the table-entry stream only (favourable to the idea: no output,
source-text, parse or source-entry traffic):
  - 256 KiB 4-way  = one block owns the i9 L2 (intra-block chains, or one chain);
  - 32 KiB 4-way   = 8 blocks interleaved per core share L2 (parse-vs-ranks check rescue);
Layouts: L-order (run index by start row) and F-order (byte-major, rank order: where select_c lands), 4 and 8 B.
Calibration: Open's link stream (4 B per retained row, D order, tour order, 1 lane).
Oracle use: sa/isa for counting the visit order only.
Usage: python3 sim_b2.py ID... > sim_b2.jsonl   (<= 8 ids)
"""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B


def lru_misses(lines, size, ways=4, line=64):
    nsets = size // (line * ways)
    sets = [[] for _ in range(nsets)]
    miss = 0
    for ln in lines.tolist():
        s = sets[ln % nsets]
        if ln in s:
            if s[0] != ln:
                s.remove(ln); s.insert(0, ln)
        else:
            miss += 1
            s.insert(0, ln)
            if len(s) > ways:
                s.pop()
    return miss


def main(ids):
    for i in ids:
        b = B.load(i)
        st, ln, by = b.runs()
        r = len(st)
        isa = b.isa()
        run_of = np.repeat(np.arange(r), ln)           # run index of each row
        rr = run_of[isa]                                # run of x_t, t = 0..n-1 (time order)
        # first-visit time of each run
        first = np.full(r, b.n, np.int64)
        np.minimum.at(first, rr, np.arange(b.n))
        order = np.argsort(first, kind='stable')
        order = order[first[order] >= 1]                # x_0 is free (B2: r - [x_0 singleton])
        fpos = np.empty(r, np.int64)                    # F-order (byte-major, rank) position of each run
        fpos[np.argsort(by, kind='stable')] = np.arange(r)
        out = dict(block=i, n=b.n, r=r, events=int(len(order)))
        for lay, idx in (('L', order), ('F', fpos[order])):
            for esz in (4, 8):
                lines = (idx * esz) // 64
                for size in (256 * 1024, 32 * 1024):
                    out[f'b2_{lay}{esz}_{size//1024}k'] = lru_misses(lines, size) / len(order)
        # Open calibration: links stream, D-rank of retained rows in tour order
        keep = b.open_retained()
        rows, t, lens = b.tour(keep)
        drank = np.cumsum(keep) - 1
        dl = drank[rows] * 4 // 64
        out['m'] = int(keep.sum())
        out['links_kib'] = out['m'] * 4 / 1024
        out['open_links_256k'] = lru_misses(dl, 256 * 1024) / len(dl)
        out['open_links_32k'] = lru_misses(dl, 32 * 1024) / len(dl)
        out['table8_kib'] = r * 8 / 1024
        print(json.dumps(out), flush=True)


if __name__ == '__main__':
    main([int(x) for x in sys.argv[1:]][:8])
