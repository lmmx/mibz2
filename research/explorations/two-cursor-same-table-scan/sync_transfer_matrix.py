#!/usr/bin/env python3
"""Transfer-matrix prediction of bzip2 Huffman bit-synchronisation, against the corpus.

Usage: python3 sync_transfer_matrix.py FILE.bz2 RUNS.json [--blocks N] [--seed S]

The decoder started at a wrong bit is a walk on the code tree; so is the true decoder. Over
i.i.d. fair bits (the source a Huffman code is matched to when its lengths are dyadic) the
pair of tree nodes is a finite Markov chain (Knuth's transfer-matrix method, propagating
probability over a finite set of boundary states bit by bit); the speculative decoder is in
step when both are at the root after the same bit. From the true node's stationary law
(a random non-boundary bit) and the speculative node at the root, the survival
P(not yet synchronised after k bits) is propagated exactly. Tables are weighted by the bits
of their own runs (RUNS.json from two_cursor_sim.py). The corpus measurement to compare
with is A of docs/journal/2026-11-27-explore/huffman-self-sync.md (bits: p50 13, p99 171,
mean 25.4 on wikidata; text mean 16.0) (431 blocks).
"""

import argparse
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
import two_cursor_sim as tc  # noqa: E402


def tree(lens):
    """Internal nodes of the canonical code: child[node][bit] = node id, or 0 at a leaf
    (back to the root, id 0). Depth of each node."""
    codes = []
    code = 0
    for ln in range(1, 21):
        for l in lens:
            if l == ln:
                codes.append((code, ln))
                code += 1
        code <<= 1
    ids = {(0, 0): 0}
    depth = [0]
    child = [[-1, -1]]
    leaves = set(codes)
    for c, ln in codes:
        for d in range(1, ln + 1):
            pre = (c >> (ln - d), d)
            par = (c >> (ln - d + 1), d - 1)
            b = pre[0] & 1
            if d == ln:
                child[ids[par]][b] = 0
            else:
                if pre not in ids:
                    ids[pre] = len(depth)
                    depth.append(d)
                    child.append([-1, -1])
                child[ids[par]][b] = ids[pre]
    ch = np.array(child)
    # an incomplete code leaves a branch unassigned: an invalid code, treat as back to root
    ch[ch < 0] = 0
    return ch, np.array(depth)


def survival(ch, depth, kmax):
    n = len(depth)
    w = 2.0 ** -depth.astype(float)
    w[0] = 0.0  # a non-boundary start
    w /= w.sum()
    # state (u, v) as u*n + v; u true node, v speculative node (starts at the root)
    p = np.zeros(n * n)
    p[np.arange(n) * n + 0] = w
    nx0 = (ch[:, 0][:, None] * n + ch[:, 0][None, :]).ravel()
    nx1 = (ch[:, 1][:, None] * n + ch[:, 1][None, :]).ravel()
    surv = np.empty(kmax)
    for k in range(kmax):
        q = np.zeros(n * n)
        np.add.at(q, nx0, 0.5 * p)
        np.add.at(q, nx1, 0.5 * p)
        q[0] = 0.0  # both at the root after this bit: synchronised, absorbed
        p = q
        surv[k] = p.sum()
        if surv[k] < 1e-6:
            surv[k + 1 :] = 0.0
            break
    return surv


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("file")
    ap.add_argument("runs")
    ap.add_argument("--blocks", type=int, default=20)
    a = ap.parse_args()
    runs = json.load(open(a.runs))
    br = tc.Bits(open(a.file, "rb").read())
    kmax = 4000
    mix = np.zeros(kmax)
    wsum = 0.0
    nb = 0
    while br.p + 32 <= br.n and nb < a.blocks:
        assert br.get(24) == 0x425A68
        br.get(8)
        while nb < a.blocks:
            magic = br.get(48)
            if magic == tc.END_MAGIC:
                br.get(32)
                br.p = (br.p + 7) // 8 * 8
                break
            eob, tables, lens_all, sels = tc.parse_block(br)
            bits_by_t = {}
            for r in runs[nb]["runs"]:
                bits_by_t[r["t"]] = bits_by_t.get(r["t"], 0) + r["bits"]
            for t, lens in enumerate(lens_all):
                wt = bits_by_t.get(t, 0)
                if wt == 0:
                    continue
                ch, depth = tree(lens)
                mix += wt * survival(ch, depth, kmax)
                wsum += wt
            br.p += runs[nb]["bits"]
            nb += 1
        else:
            break
    S = mix / wsum
    mean = 1.0 + S.sum()  # E[K] = sum_{k>=0} P(K > k), K >= 1
    cdf = 1.0 - S

    def q(x):
        return int(np.searchsorted(cdf, x) + 1)

    print(f"blocks {nb}: transfer-matrix bits to synchronise, fair i.i.d. bits: "
          f"mean {mean:.1f}, p50 {q(0.5)}, p90 {q(0.9)}, p99 {q(0.99)}, p99.9 {q(0.999)}")


if __name__ == "__main__":
    main()
