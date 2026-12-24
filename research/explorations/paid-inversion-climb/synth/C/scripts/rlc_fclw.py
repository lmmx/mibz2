#!/usr/bin/env python3
"""rlc_fclw.py (climb b, seed-words pick 2a): reference body of the forest-compressed lane walk (FCLW),
Strips -> Bands, checked row by row against the tour on the 16 captures.

Body (all exact; no elimination, no memoised hosts beyond the static container forest):
  F2  container forest: parent(s) = x iff I_s lies inside D_x (geometry). Forest state of s = composed displacement
      to its forest root's image and the forest word c_root .. c_parent c_s (text order), built parent-first.
  F3  entries: maximal J runs inside strip domains, split at F-bucket ends; literal bands: maximal J runs of thin rows
      (split at F-bucket ends and strip-image/domain breaks), emitted directly.
  F4  walk: an entry [a, z) in D_j jumps by j's forest state (one gather) into its root's image, is located in
      partition A (domains / thin runs), and either continues (inside one domain), ends (inside thin rows: one band),
      or splits at partition-A boundaries (thin pieces end, domain pieces continue). Walkers are independent.
  F5  words: each jump prepends the forest word of the domain jumped from; the band's code word is the
      concatenation plus the final F byte (= production's band word: intermediate thick bytes + L[q]).
Checks every band row (k, d, word) against the tour (walk order), counts jumps, splits, word bytes assembled,
forest words, and the band order alternations between literal and walked bands in k order.

    python3 rlc_fclw.py            # all 16 blocks; writes out/rlc_fclw.json
"""
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import rlc_census as RC  # noqa: E402
from load import blocks, load  # noqa: E402

LONG = 16


def forest(G, parent):
    ns = G["ns"]; frm, to, c = G["frm"], G["to"], G["c"]
    disp = [None] * ns; fw = [None] * ns
    for s in range(ns):
        path = []; x = s
        while disp[x] is None:
            path.append(x)
            if parent[x] < 0:
                break
            x = int(parent[x])
        if disp[x] is None:              # x is an unresolved root
            disp[x] = int(to[x] - frm[x]); fw[x] = bytes([int(c[x])]); path.pop()
        for y in reversed(path):
            p = int(parent[y])
            disp[y] = int(to[y] - frm[y]) + disp[p]; fw[y] = fw[p] + bytes([int(c[y])])
    return disp, fw


def run(b):
    B = load(b); G = RC.geometry(B)
    n = G["n"]; dom = G["dom"]; J = G["J"]; thin = G["thin"]
    parent, cls, _ = RC.classify(G)
    disp, fw = forest(G, parent)
    L = np.asarray(B.L); text = np.asarray(B.text); walk = np.asarray(B.walk, np.int64); pos = np.asarray(B.pos, np.int64)
    cnt = np.bincount(L, minlength=256); C = np.concatenate([[0], np.cumsum(cnt)])
    fbyte = np.repeat(np.arange(256), cnt)                   # F[y]
    drank = np.cumsum(thin) - 1
    krank = np.cumsum(J) - 1                                  # J rank (k axis)
    # reference per J row: src position in walk order, level
    thin_w = thin[walk]; tp = np.flatnonzero(thin_w)
    jj = np.searchsorted(tp, np.arange(n), side="right") - 1
    srcpos_w = np.where(jj >= 0, tp[np.maximum(jj, 0)], tp[-1] - n)
    srcpos = np.empty(n, np.int64); srcpos[walk] = srcpos_w   # per row
    tt = np.concatenate([text, text])
    # ---------------------------------------------------------------- F3 entries and literal bands
    fstart = np.zeros(n + 1, bool); fstart[C[:-1][cnt > 0]] = True
    jr = np.flatnonzero(J)
    brk = np.ones(len(jr), bool)
    brk[1:] = (jr[1:] != jr[:-1] + 1) | fstart[jr[1:]] | (dom[jr[1:]] != dom[jr[:-1]])
    starts = np.flatnonzero(brk); ends = np.concatenate([starts[1:], [len(jr)]])
    entries = []; lit = []
    for s0, e0 in zip(starts.tolist(), ends.tolist()):
        a, z = int(jr[s0]), int(jr[e0 - 1]) + 1
        if dom[a] >= 0:
            entries.append((a, z))
        else:
            lit.append((a, z))
    # ---------------------------------------------------------------- F4/F5 walk
    bands = []          # (k0, k1, dst0, word)
    jumps = splits = 0
    word_bytes = 0      # bytes assembled into walked band words (before dedup)
    long_bytes = 0
    per_entry_bands = []
    for (a, z) in entries:
        stack = [(a, z, a, int(dom[a]), b"")]
        nb = 0
        out = []
        while stack:
            oa, oz, a0, j, wd = stack.pop()
            jumps += 1
            a2, z2 = oa + disp[j], oz + disp[j]
            wd = fw[j] + wd
            seg = dom[a2:z2]
            if seg[0] >= 0 and (seg == seg[0]).all():
                stack.append((a2, z2, a0, int(seg[0]), wd)); continue
            if seg[0] < 0 and (seg < 0).all():
                out.append((a0, a0 + (z2 - a2), a2, wd)); continue
            splits += 1
            br = np.flatnonzero(seg[1:] != seg[:-1]) + 1
            cuts = np.concatenate([[0], br, [z2 - a2]])
            pend = []
            for u, v in zip(cuts[:-1].tolist(), cuts[1:].tolist()):
                cdom = int(seg[u])
                if cdom < 0:
                    out.append((a0 + u, a0 + v, a2 + u, wd))
                else:
                    pend.append((a2 + u, a2 + v, a0 + u, cdom, wd))
            stack.extend(reversed(pend))
        out.sort()
        for (r0, r1, d0, wd) in out:
            bands.append((int(krank[r0]), int(krank[r0]) + (r1 - r0), r0, d0, wd))
            word_bytes += len(wd) + 1
            if len(wd) >= LONG:
                long_bytes += len(wd) + 1
            nb += 1
        per_entry_bands.append(nb)
    walked = len(bands)
    for (a, z) in lit:
        bands.append((int(krank[a]), int(krank[a]) + (z - a), a, a, b""))
    bands.sort()
    # ---------------------------------------------------------------- exactness, per row
    ok = True
    kprev = 0
    for (k0, k1, r0, d0, wd) in bands:
        if k0 != kprev:
            ok = False; break
        kprev = k1
        for i in range(k1 - k0):
            y = r0 + i
            sp = srcpos[y]
            spw = sp if sp >= 0 else sp + n
            if drank[walk[spw]] != drank[d0] + i:
                ok = False; break
            lev = pos[y] - sp
            if lev != len(wd):
                ok = False; break
            ref = tt[spw + 1: spw + lev + 2].tobytes() if lev + 1 <= n else None
            if ref != wd + bytes([int(fbyte[y])]):
                ok = False; break
        if not ok:
            break
    ok = ok and kprev == int(J.sum())
    # alternations literal/walked in k order (cost of interleaving two band streams)
    kinds = [1 if len(bd[4]) or dom[bd[2]] >= 0 else 0 for bd in bands]
    alt = int(sum(1 for i in range(1, len(kinds)) if kinds[i] != kinds[i - 1]))
    fwb = sum(len(x) for x in fw)
    return dict(tag=f"{b[0]}-b{b[1]}", ns=G["ns"], m=int(thin.sum()), entries=len(entries), lit_bands=len(lit),
                walked_bands=walked, bands=len(bands), jumps=jumps, splits=splits, word_bytes=word_bytes,
                long_bytes=long_bytes, forest_word_bytes=fwb, alternations=alt, exact=bool(ok),
                max_entry_bands=max(per_entry_bands) if per_entry_bands else 0)


def main():
    rows = []
    for b in blocks():
        r = run(b)
        rows.append(r)
        print(r, flush=True)
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out" / "rlc_fclw.json").write_text(json.dumps(rows, indent=1) + "\n")
    for tag in ("x1", "dev"):
        sel = [r for r in rows if r["tag"].startswith(tag)]
        t = {k: sum(r[k] for r in sel) for k in sel[0] if isinstance(sel[0][k], (int, bool)) and k != "max_entry_bands"}
        ns = t["ns"]
        print("TOTAL", tag, t, {k: round(t[k] / ns, 3) for k in ("entries", "lit_bands", "walked_bands", "jumps",
                                                                  "splits", "word_bytes", "long_bytes", "alternations")})


if __name__ == "__main__":
    main()
