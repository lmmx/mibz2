#!/usr/bin/env python3
"""rlc_rootkids.py (climb b, seed-words pick 2a): would a second static memoisation level help FCLW?
A walker that continues always lands inside one domain D_k within its forest root's image I_r, i.e. inside the root
kid rho = I_r n D_k. Counts landings per distinct root kid (reuse), and the precompute cost of every domain root
kid's own forest walk until its first split (the super-jump), against the jumps it would save.

    python3 rlc_rootkids.py
"""
import sys
from collections import Counter
from pathlib import Path
import numpy as np
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rlc_census as RC  # noqa: E402
import rlc_fclw_lanes as FL  # noqa: E402,F401
from load import blocks, load  # noqa: E402


def run(b):
    B = load(b); G = RC.geometry(B)
    n = G["n"]; dom = G["dom"]; J = G["J"]; frm, to, w = G["frm"], G["to"], G["w"]
    parent, cls, _ = RC.classify(G)
    ns = G["ns"]
    disp = np.zeros(ns, np.int64); root = np.full(ns, -1, np.int64); done = np.zeros(ns, bool)
    for s in range(ns):
        path = []; x = s
        while not done[x]:
            path.append(x)
            if parent[x] < 0:
                break
            x = int(parent[x])
        for y in reversed(path):
            p = int(parent[y])
            if p >= 0:
                disp[y] = (to[y] - frm[y]) + disp[p]; root[y] = root[p]
            else:
                disp[y] = to[y] - frm[y]; root[y] = y
            done[y] = True
    L = np.asarray(B.L); cnt = np.bincount(L, minlength=256); C = np.concatenate([[0], np.cumsum(cnt)])
    fstart = np.zeros(n + 1, bool); fstart[C[:-1][cnt > 0]] = True
    jr = np.flatnonzero(J)
    brk = np.ones(len(jr), bool)
    brk[1:] = (jr[1:] != jr[:-1] + 1) | fstart[jr[1:]] | (dom[jr[1:]] != dom[jr[:-1]])
    st = np.flatnonzero(brk); en = np.concatenate([st[1:], [len(jr)]])
    entries = [(int(jr[s0]), int(jr[e0 - 1]) + 1) for s0, e0 in zip(st.tolist(), en.tolist()) if dom[jr[s0]] >= 0]
    land = Counter()
    jumps = 0
    for (a, z) in entries:
        stack = [(a, z, int(dom[a]))]
        while stack:
            oa, oz, j = stack.pop(); jumps += 1
            r = int(root[j]); a2, z2 = oa + disp[j], oz + disp[j]
            seg = dom[a2:z2]
            if seg[0] >= 0 and (seg == seg[0]).all():
                land[(r, int(seg[0]))] += 1
                stack.append((a2, z2, int(seg[0]))); continue
            if seg[0] < 0 and (seg < 0).all():
                continue
            br = np.flatnonzero(seg[1:] != seg[:-1]) + 1
            cuts = np.concatenate([[0], br, [z2 - a2]])
            for u, v in zip(cuts[:-1].tolist(), cuts[1:].tolist()):
                if seg[u] >= 0:
                    land[(r, int(seg[u]))] += 1
                    stack.append((a2 + u, a2 + v, int(seg[u])))
    # precompute cost: every domain root kid rho = I_r n D_k walks with forest jumps until its first split / end
    pre = 0; nkids = 0
    for r in range(ns):
        if parent[r] >= 0:
            continue
        seg = dom[to[r]:to[r] + w[r]]
        if (seg < 0).all():
            continue
        br = np.flatnonzero(seg[1:] != seg[:-1]) + 1
        cuts = np.concatenate([[0], br, [w[r]]])
        for u, v in zip(cuts[:-1].tolist(), cuts[1:].tolist()):
            k = int(seg[u])
            if k < 0:
                continue
            nkids += 1
            a, z, j = to[r] + u, to[r] + v, k
            while True:
                pre += 1
                a2, z2 = a + disp[j], z + disp[j]
                sg = dom[a2:z2]
                if sg[0] >= 0 and (sg == sg[0]).all():
                    a, z, j = a2, z2, int(sg[0]); continue
                break
    reuse = np.array(list(land.values()))
    return dict(tag=f"{b[0]}-b{b[1]}", ns=ns, jumps=jumps, landings=int(reuse.sum()), kids_landed=len(land),
                once=int((reuse == 1).sum()), domain_root_kids=nkids, precompute_jumps=pre)


def main():
    tot = {}
    for b in blocks():
        r = run(b); print(r, flush=True)
        t = tot.setdefault(b[0], Counter()); t.update({k: v for k, v in r.items() if isinstance(v, int)})
    for k, t in tot.items():
        print("TOTAL", k, dict(t), "landings per landed kid", round(t["landings"] / t["kids_landed"], 2),
              "landed once share", round(t["once"] / t["kids_landed"], 3))


if __name__ == "__main__":
    main()
