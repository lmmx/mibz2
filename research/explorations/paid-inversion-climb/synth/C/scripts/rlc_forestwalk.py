#!/usr/bin/env python3
"""rlc_forestwalk.py (climb b, seed-words pick 2a): dependency-free entry walks with only the static container
forest compressed. Each entry (maximal J run inside a strip domain) jumps by the composed forest map of its
domain's strip to that strip's forest root image, is located in partition A (domains / thin runs), splits where it
straddles, and continues until every piece is in thin rows (a band). No node is memoised beyond the forest, so no
action waits on another. Counts jumps (forest-state gathers + partition-A locates) and splits per band, exact
against the census bands (flat cells x J runs).

    python3 rlc_forestwalk.py
"""
import sys
from pathlib import Path
import numpy as np
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rlc_census as RC  # noqa: E402
from load import blocks, load  # noqa: E402


def forest_state(G, parent):
    """composed displacement and LF length from each strip's domain to its forest root's image."""
    ns = G["ns"]; frm, to = G["frm"], G["to"]
    disp = np.full(ns, -1 << 62, np.int64); ln = np.zeros(ns, np.int64); root = np.full(ns, -1, np.int64)
    for s in range(ns):
        path = []; x = s
        while disp[x] == -1 << 62:
            path.append(x)
            if parent[x] < 0:
                break
            x = parent[x]
        # x is either a root (unresolved, last in path) or resolved
        if disp[x] == -1 << 62:
            disp[x] = to[x] - frm[x]; ln[x] = 1; root[x] = x; path.pop()
        for y in reversed(path):
            p = parent[y]
            disp[y] = (to[y] - frm[y]) + disp[p]; ln[y] = 1 + ln[p]; root[y] = root[p]
    return disp, ln, root


def run(b):
    B = load(b); G = RC.geometry(B)
    parent, cls, _ = RC.classify(G)
    disp, ln, root = forest_state(G, parent)
    dom, J, n = G["dom"], G["J"], G["n"]
    frm, w = G["frm"], G["w"]
    # entries: maximal J runs inside each domain
    work = []
    for j in range(G["ns"]):
        seg = J[frm[j]:frm[j] + w[j]]
        if not seg.any():
            continue
        x = np.flatnonzero(seg); br = np.flatnonzero(np.diff(x) != 1)
        st = np.concatenate([[x[0]], x[br + 1]]) + frm[j]; sp = np.concatenate([x[br], [x[-1]]]) + frm[j] + 1
        for a, z in zip(st.tolist(), sp.tolist()):
            work.append((a, z, j))
    entries = len(work)
    jumps = splits = bands = 0
    per_band = []
    stack = [(a, z, j, 0) for (a, z, j) in work]
    while stack:
        a, z, j, depth = stack.pop()
        jumps += 1
        a2, z2 = a + disp[j], z + disp[j]
        d0, d1 = dom[a2], dom[z2 - 1]
        if d0 == d1 and d0 >= 0 and (dom[a2:z2] == d0).all():
            stack.append((a2, z2, int(d0), depth + 1)); continue
        if d0 == d1 and d0 < 0 and (dom[a2:z2] < 0).all():
            bands += 1; per_band.append(depth + 1); continue
        # straddles partition A: split at cell boundaries
        seg = dom[a2:z2]
        br = np.flatnonzero(seg[1:] != seg[:-1]) + 1
        cuts = np.concatenate([[0], br, [z2 - a2]])
        splits += 1
        for u, v in zip(cuts[:-1].tolist(), cuts[1:].tolist()):
            c = seg[u]
            if c < 0:
                bands += 1; per_band.append(depth + 1)
            else:
                stack.append((a2 + u, a2 + v, int(c), depth + 1))
    pb = np.array(per_band)
    return dict(tag=f"{b[0]}-b{b[1]}", ns=G["ns"], entries=entries, jumps=jumps, splits=splits, nonlit_bands=bands,
                jumps_per_band_mean=float(pb.mean()), jumps_per_band_p90=int(np.percentile(pb, 90)),
                jumps_per_band_max=int(pb.max()))


def main():
    tot = {}
    for b in blocks():
        r = run(b)
        print(r, flush=True)
        t = tot.setdefault(b[0], {})
        for k, v in r.items():
            if isinstance(v, int):
                t[k] = t.get(k, 0) + v
    for k, t in tot.items():
        print("TOTAL", k, t, "jumps/strip", round(t["jumps"] / t["ns"], 3), "jumps/band", round(t["jumps"] / t["nonlit_bands"], 2))


if __name__ == "__main__":
    main()
