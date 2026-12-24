"""Reuse distance of the link line of dead (skipped) visits vs all visits (literal-streaks R1), to test the
'skipped visits are the cheap ones' lesson for skip-wiring K=2 (x literal, y literal in a w>=W0 thin run).
Link line = D-rank // 16 (64-byte line of u32 links). Distance = visits since that line was last touched in
Open's tour order (first touch = inf). Analysis only (oracle tour).
usage: reuse.py W0 IDS"""
import sys, json, collections
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import numpy as np
W0 = int(sys.argv[1]); ids = [int(x) for x in sys.argv[2].split(",")]
edges = [0, 17, 65, 257, 1025, 4097, 16385, 10**12]
hd = np.zeros(len(edges), np.int64); ha = np.zeros(len(edges), np.int64)
for i in ids:
    b = B.load(i); n, p = b.n, b.p
    st, ln, by = b.runs(); mask = b.open_retained(); R = np.flatnonzero(mask); m = len(R)
    rows, t, lens = b.tour(mask)
    D = np.full(n, -1, np.int64); D[R] = np.arange(m)
    anc = np.zeros(n, bool); anc[R[(D[p] + (np.arange(96) * m) // 96) % m]] = True
    wrow = np.repeat(ln, ln); psi = b.psi()
    skp = (wrow >= W0) & (wrow <= 16) & mask[psi] & (np.arange(n) != p) & ~anc
    y = np.roll(rows, -1); sk = ((lens == 1) & skp[y]).tolist()
    dead = np.zeros(m, bool); j = 0
    while j < m:
        if j + 1 < m and sk[j]: dead[j + 1] = True; j += 2
        else: j += 1
    line = D[rows] // 16
    last = {}
    dist = np.empty(m, np.int64)
    for k, ln_ in enumerate(line.tolist()):
        dist[k] = k - last[ln_] if ln_ in last else 10**12
        last[ln_] = k
    bd = np.searchsorted(edges, dist, side="right") - 1
    hd += np.bincount(bd[dead], minlength=len(edges)); ha += np.bincount(bd, minlength=len(edges))
lab = ["1-16", "17-64", "65-256", "257-1024", "1025-4096", "4097-16384", ">16384"]
print("visit-distance bucket   dead_share   all_share")
for k in range(len(edges) - 1):
    print(f"{lab[k]:>12s}  {hd[k]/hd.sum():9.4f}  {ha[k]/ha.sum():9.4f}")
print(f"{'first-touch':>12s}  {hd[-1]/hd.sum():9.4f}  {ha[-1]/ha.sum():9.4f}")
print("dead", int(hd.sum()), "all", int(ha.sum()))
