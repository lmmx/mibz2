#!/usr/bin/env python3
"""rlc_fclw_lanes.py (climb b, seed-words pick 2a): bookkeeping counts of the FCLW body that the reference
(rlc_fclw.py) does not price: per-entry jump totals, lane imbalance when entries are cut into K contiguous chunks
(k order kept, so bands need no sort), word bytes that a split must hand to each extra domain piece, forest
traversal (memoised parent-first) loop exits, and jumps per walked band.

    python3 rlc_fclw_lanes.py
"""
import sys
from pathlib import Path
import numpy as np
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rlc_census as RC  # noqa: E402
from load import blocks, load  # noqa: E402


def run(b, K=12):
    B = load(b); G = RC.geometry(B)
    n = G["n"]; dom = G["dom"]; J = G["J"]; frm, to, w, c = G["frm"], G["to"], G["w"], G["c"]
    parent, cls, _ = RC.classify(G)
    ns = G["ns"]
    # memoised parent-first forest traversal in strip (domain) order: count parent-not-done events and walk-ups
    done = np.zeros(ns, bool); disp = np.zeros(ns, np.int64); flen = np.zeros(ns, np.int64)
    notdone_events = walkups = 0
    for s in range(ns):
        if done[s]:
            continue
        path = []; x = s
        while not done[x]:
            path.append(x)
            if parent[x] < 0:
                break
            x = int(parent[x])
        if parent[s] >= 0 and not done[int(parent[s])]:
            notdone_events += 1
        walkups += len(path)
        for y in reversed(path):
            p = int(parent[y])
            if p >= 0 and done[p]:
                disp[y] = (to[y] - frm[y]) + disp[p]; flen[y] = 1 + flen[p]
            else:
                disp[y] = to[y] - frm[y]; flen[y] = 1
            done[y] = True
    # entries in k order
    L = np.asarray(B.L); cnt = np.bincount(L, minlength=256); C = np.concatenate([[0], np.cumsum(cnt)])
    fstart = np.zeros(n + 1, bool); fstart[C[:-1][cnt > 0]] = True
    jr = np.flatnonzero(J)
    brk = np.ones(len(jr), bool)
    brk[1:] = (jr[1:] != jr[:-1] + 1) | fstart[jr[1:]] | (dom[jr[1:]] != dom[jr[:-1]])
    st = np.flatnonzero(brk); en = np.concatenate([st[1:], [len(jr)]])
    entries = [(int(jr[s0]), int(jr[e0 - 1]) + 1) for s0, e0 in zip(st.tolist(), en.tolist()) if dom[jr[s0]] >= 0]
    ej = []; split_copy_bytes = 0; pushed = 0; per_band = []
    for (a, z) in entries:
        stack = [(a, z, int(dom[a]), 0)]; jt = 0
        while stack:
            oa, oz, j, wl = stack.pop()
            jt += 1
            a2, z2 = oa + disp[j], oz + disp[j]; wl += flen[j]
            seg = dom[a2:z2]
            if seg[0] >= 0 and (seg == seg[0]).all():
                stack.append((a2, z2, int(seg[0]), wl)); continue
            if seg[0] < 0 and (seg < 0).all():
                per_band.append(wl); continue
            br = np.flatnonzero(seg[1:] != seg[:-1]) + 1
            cuts = np.concatenate([[0], br, [z2 - a2]])
            dpieces = [(u, v) for u, v in zip(cuts[:-1].tolist(), cuts[1:].tolist()) if seg[u] >= 0]
            tpieces = len(cuts) - 1 - len(dpieces)
            per_band.extend([wl] * tpieces)
            # every domain piece beyond the first needs its own copy of the accumulated suffix (or a rope ref)
            split_copy_bytes += wl * max(0, len(dpieces) - 1)
            pushed += len(dpieces)
            for (u, v) in reversed(dpieces):
                stack.append((a2 + u, a2 + v, int(seg[u]), wl))
        ej.append(jt)
    ej = np.array(ej, np.int64)
    tot = int(ej.sum())
    # K contiguous chunks of equal entry count, and of equal (oracle) jump totals; makespan = max chunk
    def makespan(bounds):
        return max(int(ej[bounds[i]:bounds[i + 1]].sum()) for i in range(K))
    eq_count = [round(i * len(ej) / K) for i in range(K + 1)]
    cs = np.concatenate([[0], np.cumsum(ej)])
    eq_work = [int(np.searchsorted(cs, i * tot / K)) for i in range(K + 1)]; eq_work[-1] = len(ej)
    return dict(tag=f"{b[0]}-b{b[1]}", ns=ns, entries=len(ej), jumps=tot, notdone=notdone_events, walkups=walkups,
                split_copy_bytes=split_copy_bytes, pushed=pushed,
                eff_count=tot / K / makespan(eq_count), eff_work=tot / K / makespan(eq_work),
                ej_max=int(ej.max()), ej_mean=float(ej.mean()),
                band_jl_mean=float(np.mean(per_band)))


def main():
    rows = [run(b) for b in blocks()]
    for r in rows:
        print({k: (round(v, 3) if isinstance(v, float) else v) for k, v in r.items()})
    for tag in ("x1", "dev"):
        sel = [r for r in rows if r["tag"].startswith(tag)]
        t = {k: sum(r[k] for r in sel) for k in ("ns", "entries", "jumps", "notdone", "walkups", "split_copy_bytes", "pushed")}
        w = sum(r["jumps"] for r in sel)
        print("TOTAL", tag, t, "notdone/strip", round(t["notdone"] / t["ns"], 3), "walkups/strip", round(t["walkups"] / t["ns"], 3),
              "split_copy_bytes/strip", round(t["split_copy_bytes"] / t["ns"], 3),
              "lane eff (equal count)", round(sum(r["eff_count"] * r["jumps"] for r in sel) / w, 3),
              "(equal work)", round(sum(r["eff_work"] * r["jumps"] for r in sel) / w, 3))


if __name__ == "__main__":
    main()
