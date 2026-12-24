#!/usr/bin/env python3
"""LZ77 cut-row classes split by the length of the phrase that ends at the cut (12 census blocks).
usage: python3 cut_by_len.py -> results/cut_by_len.txt (stdout)"""
import pathlib, sys
import numpy as np
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools")); sys.path.insert(0, str(HERE))
import blocks as B, ct
from lz_census import FIT, HELD, row_classes
E = [1, 8, 64, 256, 10**9]
acc = {}
for i in FIT + HELD:
    b = B.load(i); isa = b.isa(); cls = row_classes(b)
    LPF, SRC, DIST = ct.lpf(b.sa, b.lcp); st, ln = ct.greedy(LPF)
    rows = isa[st[1:]]; L = ln[:-1]  # phrase ending at cut st[k+1] is phrase k
    g = np.searchsorted(E, L, side="right") - 1
    for k in range(len(E) - 1):
        s = g == k
        a = acc.setdefault(k, dict(cuts=0, bytes=0, **{c: 0 for c in ("retained", "run_head", "width1", "thick_interior")}))
        a["cuts"] += int(s.sum()); a["bytes"] += int(L[s].sum())
        for c in ("retained", "run_head", "width1", "thick_interior"):
            a[c] += int(cls[c][rows[s]].sum())
print("| phrase length before the cut | cuts | % of cuts | % of bytes | retained % | run head % | width-1 % | thick interior % |")
print("|---|---:|---:|---:|---:|---:|---:|---:|")
C = sum(a["cuts"] for a in acc.values()); Bt = sum(a["bytes"] for a in acc.values())
for k, nm in enumerate(["1-7", "8-63", "64-255", ">=256"]):
    a = acc[k]
    print(f"| {nm} | {a['cuts']:,} | {100*a['cuts']/C:.1f} | {100*a['bytes']/Bt:.1f} | " + " | ".join(f"{100*a[c]/a['cuts']:.1f}" for c in ("retained", "run_head", "width1", "thick_interior")) + " |")

# ---- source facts by phrase length (copy phrases), same 12 blocks
print()
print("| phrase length | phrases | rank dist 1 % | rank dist <= 4 % | text dist median | text dist > 128K % | src start is a cut % | twin prefix / length (rd 1) |")
print("|---|---:|---:|---:|---:|---:|---:|---:|")
E2 = [1, 8, 64, 256, 10**9]
acc2 = {k: dict(n=0, rd1=0, rd4=0, far=0, al=0, tw=0, tl=0, td=[]) for k in range(4)}
for i in FIT + HELD:
    b = B.load(i); isa = b.isa(); n = b.n
    LPF, SRC, DIST = ct.lpf(b.sa, b.lcp); st, ln = ct.greedy(LPF)
    cp = LPF[st] > 0
    iscut = np.zeros(n, bool); iscut[st] = True
    t, l, s, d = st[cp], ln[cp], SRC[st[cp]], DIST[st[cp]]
    g = np.searchsorted(E2, l, side="right") - 1
    for k in range(4):
        m = g == k
        a = acc2[k]
        a["n"] += int(m.sum()); a["rd1"] += int((m & (d == 1)).sum()); a["rd4"] += int((m & (d <= 4)).sum())
        a["far"] += int((m & (t - s > 131072)).sum()); a["al"] += int(iscut[s[m]].sum()); a["td"].append(t[m] - s[m])
        # twin prefix for rd 1 in this class
        mm = np.flatnonzero(m & (d == 1))
        tw = np.zeros(len(mm), np.int64); alive = np.ones(len(mm), bool)
        for kk in range(int(l[mm].max()) if len(mm) else 0):
            idx = np.flatnonzero(alive & (kk < l[mm]))
            if not len(idx):
                break
            adj = np.abs(isa[t[mm][idx] + kk] - isa[s[mm][idx] + kk]) == 1
            tw[idx[adj]] += 1; alive[idx[~adj]] = False
        a["tw"] += int(tw.sum()); a["tl"] += int(l[mm].sum())
for k, nm in enumerate(["1-7", "8-63", "64-255", ">=256"]):
    a = acc2[k]; td = np.concatenate(a["td"])
    print(f"| {nm} | {a['n']:,} | {100*a['rd1']/a['n']:.1f} | {100*a['rd4']/a['n']:.1f} | {np.median(td):,.0f} | {100*a['far']/a['n']:.1f} | {100*a['al']/a['n']:.1f} | {a['tw']/max(1,a['tl']):.3f} |")
