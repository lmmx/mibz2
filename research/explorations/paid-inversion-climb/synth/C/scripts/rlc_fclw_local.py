#!/usr/bin/env python3
"""rlc_fclw_local.py (climb b, seed-words pick 2a): the FCLW body in the representation that is priced.

Representation (new artefact `RootLocal`, see synth/types.md):
  * roots = strips whose image is not inside one domain (thin-only or straddling images); the local space is the
    concatenation of the root images, root r at base R_r.
  * per strip s: L_s = R_root(s) + disp_s - to_root(s), so a row y in D_s jumps to local x = y + L_s (disp_s = the
    composed container-forest translation of s to its root's image; root(s) its forest root).
  * kids = the cells of partition A (strip domains, maximal thin runs) cut to each root image, in local order.
    Kid record: local start/end, kind, and either delta (domain kid k: next local x' = x + delta, the forest jump
    of k composed with the local->row map of the root) and the forest word of k, or dterm (thin kid: d = x + dterm).
  * locate: kid = rank of x among kid starts (a bitvector over the local space in the body; searchsorted here).
Walk: an entry [a, z) (J rows inside D_j) starts at x = a + L_j with word fw[j]; per jump: kid = rank(x); if the
range crosses kid.end: split at kid ends; thin kid -> band (k, len, d, word); domain kid -> x += delta, word =
fw[k] + word. Every band row (k, d, word) is checked against the tour (walk order), as in rlc_fclw.py.
Also: working-set bytes of the global and the local representations, forest-word length per jump, word-length
classes (literal 0, inline 1..15, LONG >= 16 as the seal codes them), per-block word bytes, and the shipped
steps / initial nodes from the shipped-kernel replay (ind_elimsim.py) for all 16 blocks.

    python3 rlc_fclw_local.py        # all 16 blocks; writes out/rlc_fclw_local.json
"""
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rlc_census as RC  # noqa: E402
import ind_elimsim as ES  # noqa: E402
from load import blocks, load  # noqa: E402


def forest(G, parent):
    ns = G["ns"]; frm, to, c = G["frm"], G["to"], G["c"]
    disp = np.zeros(ns, np.int64); root = np.full(ns, -1, np.int64); fw = [None] * ns
    done = np.zeros(ns, bool)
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
                disp[y] = int(to[y] - frm[y]) + disp[p]; root[y] = root[p]; fw[y] = fw[p] + bytes([int(c[y])])
            else:
                disp[y] = int(to[y] - frm[y]); root[y] = y; fw[y] = bytes([int(c[y])])
            done[y] = True
    return disp, root, fw


def run(b):
    B = load(b); G = RC.geometry(B)
    n = G["n"]; dom = G["dom"]; J = G["J"]; thin = G["thin"]; frm, to, w = G["frm"], G["to"], G["w"]
    ns = G["ns"]
    parent, cls, _ = RC.classify(G)
    disp, root, fw = forest(G, parent)
    roots = np.flatnonzero(parent < 0)
    R = np.zeros(ns, np.int64); acc = 0
    for r in roots.tolist():
        R[r] = acc; acc += int(w[r])
    local_rows = acc
    Ls = R[root] + disp - to[root]                                  # per strip
    drank = np.cumsum(thin) - 1
    # kids: cut each root image at partition-A boundaries
    ks, ke, kk, kd = [], [], [], []                                  # local start, end, kind(k or -1), delta/dterm
    for r in roots.tolist():
        seg = dom[to[r]:to[r] + w[r]]
        br = np.flatnonzero(seg[1:] != seg[:-1]) + 1
        cuts = np.concatenate([[0], br, [w[r]]])
        for u, v in zip(cuts[:-1].tolist(), cuts[1:].tolist()):
            k = int(seg[u]); xs = int(R[r]) + u
            ks.append(xs); ke.append(int(R[r]) + v); kk.append(k)
            row0 = int(to[r]) + u
            if k >= 0:
                kd.append(int(to[r]) - int(R[r]) + int(Ls[k]))      # x' = x + delta
            else:
                kd.append(int(drank[row0]) - xs)                     # d = x + dterm
    ks = np.array(ks, np.int64); ke = np.array(ke, np.int64); kk = np.array(kk, np.int64); kd = np.array(kd, np.int64)
    nkids = len(ks); dom_kids = int((kk >= 0).sum())
    # entries and literal bands (as rlc_fclw.py)
    L = np.asarray(B.L); cnt = np.bincount(L, minlength=256); C = np.concatenate([[0], np.cumsum(cnt)])
    fstart = np.zeros(n + 1, bool); fstart[C[:-1][cnt > 0]] = True
    fbyte = np.repeat(np.arange(256), cnt)
    krank = np.cumsum(J) - 1
    jr = np.flatnonzero(J)
    brk = np.ones(len(jr), bool)
    brk[1:] = (jr[1:] != jr[:-1] + 1) | fstart[jr[1:]] | (dom[jr[1:]] != dom[jr[:-1]])
    st = np.flatnonzero(brk); en = np.concatenate([st[1:], [len(jr)]])
    bands = []; jumps = 0; splits = 0; flen_hist = np.zeros(4, np.int64)   # flen <=8, <=16, <=32, >32
    for s0, e0 in zip(st.tolist(), en.tolist()):
        a, z = int(jr[s0]), int(jr[e0 - 1]) + 1
        j = int(dom[a])
        if j < 0:
            bands.append((int(krank[a]), z - a, int(drank[a]), b"", a)); continue
        k0 = int(krank[a])
        stack = [(a + int(Ls[j]), z - a, k0, fw[j], len(fw[j]))]
        out = []
        while stack:
            x, ln, kk0, wd, fl = stack.pop()
            jumps += 1
            flen_hist[0 if fl <= 8 else 1 if fl <= 16 else 2 if fl <= 32 else 3] += 1
            i = int(np.searchsorted(ks, x, side="right")) - 1
            if x + ln <= ke[i]:
                pieces = [(x, ln, kk0, i)]
            else:
                splits += 1
                pieces = []; xx, rem, kc = x, ln, kk0; ii = i
                while rem > 0:
                    take = min(rem, int(ke[ii]) - xx)
                    pieces.append((xx, take, kc, ii)); xx += take; rem -= take; kc += take; ii += 1
            pend = []
            for (px, pl, pk, pi) in pieces:
                k = int(kk[pi])
                if k < 0:
                    out.append((pk, pl, px + int(kd[pi]), wd))
                else:
                    pend.append((px + int(kd[pi]), pl, pk, fw[k] + wd, len(fw[k])))
            stack.extend(reversed(pend))
        out.sort()
        for (pk, pl, d0, wd) in out:
            bands.append((pk, pl, d0, wd, -1))
    bands.sort()
    # exactness per row against the tour
    walk = np.asarray(B.walk, np.int64); pos = np.asarray(B.pos, np.int64); text = np.asarray(B.text)
    thin_w = thin[walk]; tp = np.flatnonzero(thin_w)
    jj = np.searchsorted(tp, np.arange(n), side="right") - 1
    srcpos_w = np.where(jj >= 0, tp[np.maximum(jj, 0)], tp[-1] - n)
    srcpos = np.empty(n, np.int64); srcpos[walk] = srcpos_w
    tt = np.concatenate([text, text])
    jrows = jr  # k -> row
    ok = True; kprev = 0
    for (k0, ln, d0, wd, _a) in bands:
        if k0 != kprev:
            ok = False; break
        kprev = k0 + ln
        for i in range(ln):
            y = int(jrows[k0 + i]); sp = int(srcpos[y]); spw = sp if sp >= 0 else sp + n
            if drank[walk[spw]] != d0 + i or pos[y] - sp != len(wd):
                ok = False; break
            if tt[spw + 1: spw + len(wd) + 2].tobytes() != wd + bytes([int(fbyte[y])]):
                ok = False; break
        if not ok:
            break
    ok = ok and kprev == int(J.sum())
    wl = np.array([len(bd[3]) for bd in bands])
    walked = np.array([bd[4] < 0 for bd in bands])
    # shipped replay
    S = ES.run_block(b)
    ncells = ns + int(((np.diff(np.concatenate([[1], thin.astype(np.int8)])) == 1)).sum())
    m = int(thin.sum())
    rec = dict(tag=f"{b[0]}-b{b[1]}", n=n, m=m, ns=ns, roots=len(roots), local_rows=local_rows, kids=nkids,
               dom_kids=dom_kids, cells=ncells, jumps=jumps, splits=splits, bands=len(bands),
               walked_bands=int(walked.sum()), lit0=int((wl == 0).sum()), inline=int(((wl >= 1) & (wl <= 15)).sum()),
               long=int((wl >= 16).sum()), word_bytes=int(wl.sum()), long_bytes=int(wl[wl >= 16].sum()),
               flen_le8=int(flen_hist[0]), flen_le16=int(flen_hist[1]), flen_le32=int(flen_hist[2]),
               flen_gt32=int(flen_hist[3]), fw_bytes=int(sum(len(x) for x in fw)),
               fw_max=int(max(len(x) for x in fw)),
               ws_global=int(-(-n // 480) * 64 + ncells * 16), ws_local=int(-(-local_rows // 480) * 64 + nkids * 16),
               ship_steps=int(S["steps"]), ship_init=int(S["init_nodes"]), ship_final=int(S["final"]),
               ship_put_bytes=int(S["put_bytes"]), exact=bool(ok))
    return rec


def main():
    rows = []
    for b in blocks():
        r = run(b); rows.append(r); print(r, flush=True)
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out" / "rlc_fclw_local.json").write_text(json.dumps(rows, indent=1) + "\n")
    for tag in ("x1", "dev"):
        sel = [r for r in rows if r["tag"].startswith(tag)]
        t = {k: sum(r[k] for r in sel) for k in sel[0] if k not in ("tag", "fw_max", "ws_global", "ws_local")}
        print("TOTAL", tag, t)
        print("  jumps/ship_steps", round(t["jumps"] / t["ship_steps"], 4), "jumps/strip", round(t["jumps"] / t["ns"], 3),
              "kids/strip", round(t["kids"] / t["ns"], 3), "roots/strip", round(t["roots"] / t["ns"], 3),
              "local_rows/n", round(t["local_rows"] / t["n"], 4),
              "flen>32 share", round(t["flen_gt32"] / t["jumps"], 5), "flen>16 share",
              round((t["flen_le32"] + t["flen_gt32"]) / t["jumps"], 4),
              "ws_global KiB mean/max", round(np.mean([r["ws_global"] for r in sel]) / 1024, 1),
              round(max(r["ws_global"] for r in sel) / 1024, 1),
              "ws_local KiB mean/max", round(np.mean([r["ws_local"] for r in sel]) / 1024, 1),
              round(max(r["ws_local"] for r in sel) / 1024, 1),
              "fw_max", max(r["fw_max"] for r in sel), "exact", sum(r["exact"] for r in sel))


if __name__ == "__main__":
    main()
