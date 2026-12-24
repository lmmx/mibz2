#!/usr/bin/env python3
"""rlc_fclw2.py (climb b, seed-words pick 2a): FCLW with a second static compression level (the kid forest).

Level 1 (rlc_fclw_local.py): strip container forest -> root-local space, kids = partition-A cells cut to root images,
kid record (start, end, kind, delta). Level 2: a domain kid i maps its whole interval by delta; if the image lies
inside one kid t (domain or thin), i -> t is a kid-forest edge (any sub-range of i follows it, so composing it is
exact). Compose parent-first: Delta*_i = delta_i + Delta*_t, W*_i = W*_t + fw[k_i], end kind = the chain's last kid.
A walker in kid i then jumps to the end of i's chain in one step (and lands in a thin kid -> band, or at a straddling
image -> locate and split). Counts walker jumps, kid-forest depth, composed word bytes, not-done events, and checks
every band row against the tour.

    python3 rlc_fclw2.py             # all 16 blocks; writes out/rlc_fclw2.json
"""
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rlc_census as RC  # noqa: E402
import rlc_fclw_local as FL  # noqa: E402
from load import blocks, load  # noqa: E402


def run(b):
    B = load(b); G = RC.geometry(B)
    n = G["n"]; dom = G["dom"]; J = G["J"]; thin = G["thin"]; to, w = G["to"], G["w"]
    ns = G["ns"]
    parent, cls, _ = RC.classify(G)
    disp, root, fw = FL.forest(G, parent)
    roots = np.flatnonzero(parent < 0)
    R = np.zeros(ns, np.int64); acc = 0
    for r in roots.tolist():
        R[r] = acc; acc += int(w[r])
    Ls = R[root] + disp - to[root]
    drank = np.cumsum(thin) - 1
    ks, ke, kk, kd = [], [], [], []
    for r in roots.tolist():
        seg = dom[to[r]:to[r] + w[r]]
        br = np.flatnonzero(seg[1:] != seg[:-1]) + 1
        cuts = np.concatenate([[0], br, [w[r]]])
        for u, v in zip(cuts[:-1].tolist(), cuts[1:].tolist()):
            k = int(seg[u]); xs = int(R[r]) + u
            ks.append(xs); ke.append(int(R[r]) + v); kk.append(k)
            kd.append(int(to[r]) - int(R[r]) + int(Ls[k]) if k >= 0 else int(drank[int(to[r]) + u]) - xs)
    ks = np.array(ks, np.int64); ke = np.array(ke, np.int64); kk = np.array(kk, np.int64); kd = np.array(kd, np.int64)
    nk = len(ks)
    # ---------------------------------------------------------------- level 2: kid forest
    p2 = np.full(nk, -2, np.int64)          # -2 thin kid (terminal), -1 kid root (straddling image), else parent kid
    for i in range(nk):
        if kk[i] < 0:
            continue
        a2, z2 = ks[i] + kd[i], ke[i] + kd[i]
        t = int(np.searchsorted(ks, a2, side="right")) - 1
        p2[i] = t if z2 <= ke[t] else -1
    D = np.zeros(nk, np.int64); Wst = [b""] * nk; endk = np.full(nk, -1, np.int64)   # endk: thin kid or -1 (locate)
    depth = np.zeros(nk, np.int64)
    done = np.zeros(nk, bool); notdone = 0
    for i in range(nk):
        if kk[i] < 0 or done[i]:
            continue
        path = []; x = i
        while kk[x] >= 0 and not done[x]:
            path.append(x)
            if p2[x] < 0:
                break
            x = int(p2[x])
        if len(path) > 1:
            notdone += 1
        for y in reversed(path):
            t = int(p2[y])
            if t >= 0 and kk[t] >= 0:          # parent is a domain kid: compose
                D[y] = kd[y] + D[t]; Wst[y] = Wst[t] + fw[int(kk[y])]; endk[y] = endk[t]; depth[y] = depth[t] + 1
            elif t >= 0:                       # lands in a thin kid
                D[y] = kd[y]; Wst[y] = fw[int(kk[y])]; endk[y] = t; depth[y] = 1
            else:                              # straddling image: walker locates
                D[y] = kd[y]; Wst[y] = fw[int(kk[y])]; endk[y] = -1; depth[y] = 1
            done[y] = True
    # ---------------------------------------------------------------- walk
    L = np.asarray(B.L); cnt = np.bincount(L, minlength=256); C = np.concatenate([[0], np.cumsum(cnt)])
    fstart = np.zeros(n + 1, bool); fstart[C[:-1][cnt > 0]] = True
    fbyte = np.repeat(np.arange(256), cnt)
    krank = np.cumsum(J) - 1
    jr = np.flatnonzero(J)
    brk = np.ones(len(jr), bool)
    brk[1:] = (jr[1:] != jr[:-1] + 1) | fstart[jr[1:]] | (dom[jr[1:]] != dom[jr[:-1]])
    st = np.flatnonzero(brk); en = np.concatenate([st[1:], [len(jr)]])
    bands = []; jumps = 0; locates = 0; splits = 0; entries = 0; segs = 0; wbytes = 0; wgt16 = 0; wgt32 = 0
    for s0, e0 in zip(st.tolist(), en.tolist()):
        a, z = int(jr[s0]), int(jr[e0 - 1]) + 1
        j = int(dom[a])
        if j < 0:
            bands.append((int(krank[a]), z - a, int(drank[a]), b"")); continue
        entries += 1
        stack = [(a + int(Ls[j]), z - a, int(krank[a]), fw[j])]
        jumps += 1; wbytes += len(fw[j])
        out = []
        while stack:
            x, ln, k0, wd = stack.pop()
            segs += 1
            while True:
                locates += 1
                i = int(np.searchsorted(ks, x, side="right")) - 1
                if x + ln > ke[i]:
                    splits += 1
                    pieces = []; xx, rem, kc, ii = x, ln, k0, i
                    while rem > 0:
                        take = min(rem, int(ke[ii]) - xx)
                        pieces.append((xx, take, kc, ii)); xx += take; rem -= take; kc += take; ii += 1
                    pend = []
                    for (px, pl, pk, pi) in pieces:
                        if kk[pi] < 0:
                            out.append((pk, pl, px + int(kd[pi]), wd))
                        else:
                            jumps += 1; wbytes += len(Wst[pi]); wgt16 += len(Wst[pi]) > 16; wgt32 += len(Wst[pi]) > 32
                            nx = px + int(D[pi]); nw = Wst[pi] + wd
                            if endk[pi] >= 0:
                                t = int(endk[pi]); out.append((pk, pl, nx + int(kd[t]), nw))
                            else:
                                pend.append((nx, pl, pk, nw))
                    stack.extend(reversed(pend))
                    break
                if kk[i] < 0:
                    out.append((k0, ln, x + int(kd[i]), wd)); break
                jumps += 1; wbytes += len(Wst[i]); wgt16 += len(Wst[i]) > 16; wgt32 += len(Wst[i]) > 32
                x = x + int(D[i]); wd = Wst[i] + wd
                if endk[i] >= 0:
                    t = int(endk[i]); out.append((k0, ln, x + int(kd[t]), wd)); break
        out.sort()
        bands.extend(out)
    bands.sort()
    # exactness per row against the tour
    walk = np.asarray(B.walk, np.int64); pos = np.asarray(B.pos, np.int64); text = np.asarray(B.text)
    thin_w = thin[walk]; tp = np.flatnonzero(thin_w)
    jj = np.searchsorted(tp, np.arange(n), side="right") - 1
    srcpos_w = np.where(jj >= 0, tp[np.maximum(jj, 0)], tp[-1] - n)
    srcpos = np.empty(n, np.int64); srcpos[walk] = srcpos_w
    tt = np.concatenate([text, text])
    ok = True; kprev = 0
    for (k0, ln, d0, wd) in bands:
        if k0 != kprev:
            ok = False; break
        kprev = k0 + ln
        for q in range(ln):
            y = int(jr[k0 + q]); sp = int(srcpos[y]); spw = sp if sp >= 0 else sp + n
            if drank[walk[spw]] != d0 + q or pos[y] - sp != len(wd) or \
                    tt[spw + 1: spw + len(wd) + 2].tobytes() != wd + bytes([int(fbyte[y])]):
                ok = False; break
        if not ok:
            break
    ok = ok and kprev == int(J.sum())
    dk = kk >= 0
    wst_len = np.array([len(x) for x in Wst])
    return dict(tag=f"{b[0]}-b{b[1]}", ns=ns, kids=nk, dom_kids=int(dk.sum()),
                kid_roots=int((p2 == -1).sum()), kid_to_thin=int(((p2 >= 0) & dk & np.isin(p2, np.flatnonzero(~dk))).sum()),
                kid_depth_mean=float(depth[dk].mean()), kid_depth_max=int(depth[dk].max()), kid_notdone=notdone,
                wst_bytes=int(wst_len[dk].sum()), wst_max=int(wst_len.max()), entries=entries, segments=segs,
                jumps=jumps, locates=locates, splits=splits, jump_word_bytes=wbytes, w_gt16=int(wgt16), w_gt32=int(wgt32), bands=len(bands), exact=bool(ok))


def main():
    rows = []
    for b in blocks():
        r = run(b); rows.append(r); print(r, flush=True)
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out" / "rlc_fclw2.json").write_text(json.dumps(rows, indent=1) + "\n")
    for tag in ("x1", "dev"):
        sel = [r for r in rows if r["tag"].startswith(tag)]
        keys = [k for k in sel[0] if k not in ("tag", "kid_depth_mean", "kid_depth_max", "wst_max")]
        t = {k: sum(r[k] for r in sel) for k in keys}
        ns = t["ns"]
        print("TOTAL", tag, t)
        print("  per strip:", {k: round(t[k] / ns, 3) for k in ("kids", "dom_kids", "kid_roots", "entries", "segments",
                                                                 "jumps", "locates", "splits", "jump_word_bytes",
                                                                 "wst_bytes")},
              "W*>16 share", round(t["w_gt16"] / t["jumps"], 4), "W*>32 share", round(t["w_gt32"] / t["jumps"], 4),
              "kid depth max", max(r["kid_depth_max"] for r in sel), "wst_max", max(r["wst_max"] for r in sel))


if __name__ == "__main__":
    main()
