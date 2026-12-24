#!/usr/bin/env python3
"""fclw2_adv.py (climb C/b, adversarial check of seed-words-rankcut-level-composition candidate 1, FCLW2).

An independent implementation of FCLW2 (forest-compressed lane walk), written without importing rlc_census,
rlc_fclw*, or rlc_fclw2:
  * partition A (strip domains and maximal thin runs) as sorted cells; containment by searchsorted on cell starts;
  * strip container forest with explicit three-colour cycle detection (the inventor's scripts loop forever on a
    cycle);
  * root-local space in IMAGE order (the inventor's is in L order), kids, kid forest (also with cycle detection);
  * the walk with splits, counting locates, jumps, segments, splits, entries, literal J pieces, bands, bytes.
The reference is computed separately:
  * per retained (J) row, the first return of LF to a thin row, by iterating LF built from L alone
    (stable argsort), with no tour, walk, pos or text arrays; words compared by length and two 64-bit
    polynomial hashes;
  * band boundaries (k0, len, word) against the shipped elimination replay (ind_elimsim.py, which equals
    block-costs.tsv on the 8 x1 blocks) after the seal's F-bucket split, and band counts against production.

    python3 fclw2_adv.py captures      # 16 shared captures -> out/fclw2_adv_captures.json
    python3 fclw2_adv.py small         # #4010 exhaustive small suite vs the DSL reference seal
    python3 fclw2_adv.py synth         # periodic / near-periodic / spiral blocks at LIMIT 16
"""
import json
import sys
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
sys.path.insert(0, str(INV / "synth"))

P1 = np.uint64(1_000_003)
P2 = np.uint64(0x9E3779B97F4A7C15 & 0xFFFFFFFFFFFFFF)


class Cycle(Exception):
    pass


# ------------------------------------------------------------------------------------------------ FCLW2
def fclw2(n, strips, thin, fstart, cap_iter=10_000_000):
    """strips: int64 [ns,4] (from, to, w, byte) in from order; thin: bool[n]; fstart: bool[n+1] F-bucket starts.
    Returns dict with bands [(k0, len, d, word bytes)] sorted by k0, counts, and status."""
    st = np.asarray(strips, np.int64).reshape(-1, 4)
    ns = len(st)
    frm, to, w, c = st[:, 0], st[:, 1], st[:, 2], st[:, 3]
    trank = np.cumsum(thin) - 1                      # thin rank of a thin row
    m = int(thin.sum())
    if m == 0:
        return dict(status="m0")
    # partition A cells
    cs, ce, ck = [], [], []
    x = 0
    for i in range(ns):
        f, ww = int(frm[i]), int(w[i])
        assert f >= x
        if f > x:
            cs.append(x); ce.append(f); ck.append(-1)
        cs.append(f); ce.append(f + ww); ck.append(i)
        x = f + ww
    if x < n:
        cs.append(x); ce.append(n); ck.append(-1)
    cs = np.array(cs, np.int64); ce = np.array(ce, np.int64); ck = np.array(ck, np.int64)
    ncell = len(cs)
    # R2: containment of each strip image
    ci = np.searchsorted(cs, to, side="right") - 1
    inside = (to + w <= ce[ci])
    parent = np.where(inside & (ck[ci] >= 0), ck[ci], -1)
    n_inside = int((parent >= 0).sum()); n_thinonly = int((inside & (ck[ci] < 0)).sum())
    # R3: strip forest, parent first, three colours
    col = np.zeros(ns, np.int8)
    disp = np.zeros(ns, np.int64); root = np.full(ns, -1, np.int64); fw = [b""] * ns
    met_unfinished = 0
    depth1 = np.zeros(ns, np.int64)
    for s in range(ns):
        if col[s] == 2:
            continue
        path = []
        y = s
        while True:
            if col[y] == 1:
                raise Cycle("strip-forest")
            if col[y] == 2:
                break
            col[y] = 1
            path.append(y)
            if parent[y] < 0:
                break
            y = int(parent[y])
        if len(path) > 1:
            met_unfinished += 1
        for z in reversed(path):
            p = int(parent[z])
            if p >= 0:
                disp[z] = int(to[z] - frm[z]) + disp[p]; root[z] = root[p]; fw[z] = fw[p] + bytes([int(c[z])])
                depth1[z] = depth1[p] + 1
            else:
                disp[z] = int(to[z] - frm[z]); root[z] = z; fw[z] = bytes([int(c[z])])
            col[z] = 2
    roots = np.flatnonzero(parent < 0)
    roots = roots[np.argsort(to[roots], kind="stable")]          # IMAGE order (independent choice)
    R = np.zeros(ns, np.int64)
    acc = 0
    for r in roots.tolist():
        R[r] = acc; acc += int(w[r])
    nlocal = acc
    Ls = R[root] + disp - to[root]
    # R5: kids = partition-A cells cut to root images, local order (image order)
    ks, ke, kk, kd = [], [], [], []
    for r in roots.tolist():
        a, z = int(to[r]), int(to[r] + w[r])
        cc = int(np.searchsorted(cs, a, side="right")) - 1
        while cc < ncell and cs[cc] < z:
            u, v = max(int(cs[cc]), a), min(int(ce[cc]), z)
            xs = int(R[r]) + (u - a)
            ks.append(xs); ke.append(xs + (v - u)); kk.append(int(ck[cc]))
            if ck[cc] >= 0:
                kd.append(a - int(R[r]) + int(Ls[int(ck[cc])]))          # x' = x + delta
            else:
                kd.append(int(trank[u]) - xs)                             # d = x + dterm
            cc += 1
    ks = np.array(ks, np.int64); ke = np.array(ke, np.int64); kk = np.array(kk, np.int64); kd = np.array(kd, np.int64)
    nk = len(ks)
    assert nk == 0 or (ks[0] == 0 and ke[-1] == nlocal and (ks[1:] == ke[:-1]).all())
    # R5b: kid forest with cycle detection
    p2 = np.full(nk, -2, np.int64)
    dk = np.flatnonzero(kk >= 0)
    if len(dk):
        a2 = ks[dk] + kd[dk]; z2 = ke[dk] + kd[dk]
        t = np.searchsorted(ks, a2, side="right") - 1
        p2[dk] = np.where(z2 <= ke[t], t, -1)
    Dst = np.zeros(nk, np.int64); Wst = [b""] * nk; endk = np.full(nk, -1, np.int64); dep2 = np.zeros(nk, np.int64)
    col2 = np.zeros(nk, np.int8)
    for i in dk.tolist():
        if col2[i] == 2:
            continue
        path = []
        y = i
        while True:
            if col2[y] == 1:
                raise Cycle("kid-forest")
            if col2[y] == 2 or kk[y] < 0:
                break
            col2[y] = 1
            path.append(y)
            if p2[y] < 0:
                break
            y = int(p2[y])
        for z in reversed(path):
            t2 = int(p2[z])
            if t2 >= 0 and kk[t2] >= 0:
                Dst[z] = kd[z] + Dst[t2]; Wst[z] = Wst[t2] + fw[int(kk[z])]; endk[z] = endk[t2]; dep2[z] = dep2[t2] + 1
            elif t2 >= 0:
                Dst[z] = kd[z]; Wst[z] = fw[int(kk[z])]; endk[z] = t2; dep2[z] = 1
            else:
                Dst[z] = kd[z]; Wst[z] = fw[int(kk[z])]; endk[z] = -1; dep2[z] = 1
            col2[z] = 2
    # J pieces (R4): rows in no image, cut at non-adjacency, F-bucket starts and cell changes
    img = np.zeros(n + 1, np.int64)
    np.add.at(img, to, 1); np.add.at(img, to + w, -1)
    J = np.cumsum(img)[:n] == 0
    jr = np.flatnonzero(J)
    assert len(jr) == m
    cell_of = np.searchsorted(cs, jr, side="right") - 1
    brk = np.ones(len(jr), bool)
    brk[1:] = (jr[1:] != jr[:-1] + 1) | fstart[jr[1:]] | (cell_of[1:] != cell_of[:-1])
    pst = np.flatnonzero(brk); pen = np.concatenate([pst[1:], [len(jr)]])
    bands = []
    cnt = dict(entries=0, literal=0, segments=0, locates=0, jumps=0, splits=0, jump_word_bytes=0,
               split_copy_bytes=0, w_gt32=0, max_seg_iters=0, pieces_at_split=0)
    it_total = 0
    for s0, e0 in zip(pst.tolist(), pen.tolist()):
        a, ln0 = int(jr[s0]), e0 - s0
        j = int(ck[cell_of[s0]])
        if j < 0:
            cnt["literal"] += 1
            bands.append((s0, ln0, int(trank[a]), b""))
            continue
        cnt["entries"] += 1
        cnt["jumps"] += 1; cnt["jump_word_bytes"] += len(fw[j])
        stack = [(a + int(Ls[j]), ln0, s0, fw[j])]
        out = []
        while stack:
            x, ln, k0, wd = stack.pop()
            cnt["segments"] += 1
            seg_it = 0
            while True:
                cnt["locates"] += 1; seg_it += 1; it_total += 1
                if it_total > cap_iter:
                    raise Cycle("walk-cap")
                i = int(np.searchsorted(ks, x, side="right")) - 1
                if x + ln > ke[i]:
                    cnt["splits"] += 1
                    xx, rem, kc, ii = x, ln, k0, i
                    pend = []
                    first_piece = True
                    while rem > 0:
                        take = min(rem, int(ke[ii]) - xx)
                        cnt["pieces_at_split"] += 1
                        if kk[ii] < 0:
                            out.append((kc, take, xx + int(kd[ii]), wd))
                        else:
                            cnt["jumps"] += 1; cnt["jump_word_bytes"] += len(Wst[ii])
                            cnt["w_gt32"] += len(Wst[ii]) > 32
                            if not first_piece:
                                cnt["split_copy_bytes"] += len(wd)
                            nx = xx + int(Dst[ii]); nw = Wst[ii] + wd
                            if endk[ii] >= 0:
                                out.append((kc, take, nx + int(kd[int(endk[ii])]), nw))
                            else:
                                pend.append((nx, take, kc, nw))
                        first_piece = False
                        xx += take; rem -= take; kc += take; ii += 1
                    stack.extend(reversed(pend))
                    break
                if kk[i] < 0:
                    out.append((k0, ln, x + int(kd[i]), wd))
                    break
                cnt["jumps"] += 1; cnt["jump_word_bytes"] += len(Wst[i]); cnt["w_gt32"] += len(Wst[i]) > 32
                x += int(Dst[i]); wd = Wst[i] + wd
                if endk[i] >= 0:
                    out.append((k0, ln, x + int(kd[int(endk[i])]), wd))
                    break
            cnt["max_seg_iters"] = max(cnt["max_seg_iters"], seg_it)
        out.sort()
        bands.extend(out)
    bands.sort()
    wst_len = np.array([len(Wst[i]) for i in dk.tolist()], np.int64)
    res = dict(status="ok", n=n, m=m, ns=ns, cells=ncell, inside=n_inside, thin_only=n_thinonly,
               roots=len(roots), local_rows=nlocal, kids=nk, dom_kids=len(dk), kid_roots=int((p2[dk] == -1).sum()),
               forest_depth_max=int(depth1.max()) if ns else 0, met_unfinished=met_unfinished,
               fw_bytes=int(sum(len(x) for x in fw)),
               kid_depth_max=int(dep2[dk].max()) if len(dk) else 0, wst_bytes=int(wst_len.sum()),
               wst_max=int(wst_len.max()) if len(dk) else 0, jpieces=len(pst), bands=len(bands), **cnt)
    res["band_list"] = bands
    res["cells_arr"] = (cs, ce, ck)
    return res


# ------------------------------------------------------------------------------------------------ references
def lf_from_L(L):
    order = np.argsort(L, kind="stable")
    LF = np.empty(len(L), np.int64)
    LF[order] = np.arange(len(L))
    return LF


def reference_rows(L, thin, J):
    """Per J row in k order: (d, len, h1, h2) of the first return of LF to a thin row, from L alone."""
    LF = lf_from_L(L)
    trank = np.cumsum(thin) - 1
    jr = np.flatnonzero(J)
    cur = jr.copy()
    ln = np.zeros(len(jr), np.int64)
    h1 = np.zeros(len(jr), np.uint64); h2 = np.zeros(len(jr), np.uint64)
    pw1 = np.ones(len(jr), np.uint64); pw2 = np.ones(len(jr), np.uint64)
    act = np.flatnonzero(~thin[cur])
    rounds = 0
    with np.errstate(over="ignore"):
        while len(act):
            rounds += 1
            if rounds > len(L) + 1:
                raise Cycle("reference")
            r = cur[act]
            b = L[r].astype(np.uint64)
            h1[act] += b * pw1[act]; h2[act] += b * pw2[act]
            pw1[act] *= P1; pw2[act] *= P2
            ln[act] += 1
            cur[act] = LF[r]
            act = act[~thin[cur[act]]]
    return trank[cur], ln, h1, h2, rounds


def word_hash(wd):
    a = np.frombuffer(wd, np.uint8).astype(np.uint64)[::-1]       # last byte gets P^0
    if len(a) == 0:
        return np.uint64(0), np.uint64(0)
    with np.errstate(over="ignore"):
        p1 = np.cumprod(np.concatenate([[np.uint64(1)], np.full(len(a) - 1, P1, np.uint64)]))
        p2 = np.cumprod(np.concatenate([[np.uint64(1)], np.full(len(a) - 1, P2, np.uint64)]))
        return np.uint64((a * p1).sum()), np.uint64((a * p2).sum())


def check_rows(res, ref):
    d, ln, h1, h2, _ = ref
    m = len(d)
    bd = np.full(m, -1, np.int64); bl = np.full(m, -1, np.int64)
    bh1 = np.zeros(m, np.uint64); bh2 = np.zeros(m, np.uint64)
    kprev = 0
    for (k0, l, d0, wd) in res["band_list"]:
        if k0 != kprev:
            return False, f"gap at k {kprev} vs {k0}"
        kprev = k0 + l
        bd[k0:k0 + l] = d0 + np.arange(l)
        bl[k0:k0 + l] = len(wd)
        x1, x2 = word_hash(wd)
        bh1[k0:k0 + l] = x1; bh2[k0:k0 + l] = x2
    if kprev != m:
        return False, f"covered {kprev} of {m}"
    bad = np.flatnonzero((bd != d) | (bl != ln) | (bh1 != h1) | (bh2 != h2))
    return len(bad) == 0, (f"{len(bad)} rows differ, first k {int(bad[0])}" if len(bad) else "ok")


def jrows(n, strips):
    img = np.zeros(n + 1, np.int64)
    if len(strips):
        np.add.at(img, strips[:, 1], 1); np.add.at(img, strips[:, 1] + strips[:, 2], -1)
    return np.cumsum(img)[:n] == 0


def shipped_bands(Bns, L, thin):
    """Bands of the shipped elimination replay (ind_elimsim) after the seal's F-bucket split: [(k0, len, word)].
    The k-th retained row's F byte: J rows of bucket c number the thin rows whose L byte is c."""
    import ind_elimsim as ES
    prev, nxt, width, word, _kind, _ns = ES.arena(Bns)
    steps, _puts, _pb = ES.eliminate(prev, nxt, width, word, Bns.n)
    fin = ES.final_pieces(prev, nxt, width, word)
    thin_c = np.bincount(L[thin], minlength=256)
    ends = np.cumsum(thin_c)
    out = []
    k = 0
    bi = 0
    for (_i, wdt, wd) in fin:
        left = wdt
        while left:
            while ends[bi] <= k:
                bi += 1
            take = min(left, int(ends[bi]) - k)
            out.append((k, take, bytes(wd)))
            k += take; left -= take
    return out, steps


# ------------------------------------------------------------------------------------------------ drivers
def run_captures():
    from load import blocks, load
    rows = []
    costs = {}
    tsv = INV.parents[2] / "research/cost-map/results/block-costs.tsv"
    lines = tsv.read_text().splitlines()
    hdr = lines[0].split("\t")
    for r in lines[1:]:
        f = dict(zip(hdr, r.split("\t")))
        costs[int(f["block"])] = f
    for b in blocks():
        t0 = time.time()
        B = load(b)
        L = np.asarray(B.L); n = B.n
        st = np.asarray(B.strips, np.int64)
        thin = np.ones(n, bool)
        for f, _t, ww, _c in st.tolist():
            thin[f:f + ww] = False
        assert (thin == np.asarray(B.thin)).all()
        cntL = np.bincount(L, minlength=256)
        C = np.concatenate([[0], np.cumsum(cntL)])
        fstart = np.zeros(n + 1, bool); fstart[C[:-1][cntL > 0]] = True
        res = fclw2(n, st, thin, fstart)
        J = jrows(n, st)
        ref = reference_rows(L, thin, J)
        ok, msg = check_rows(res, ref)
        from types import SimpleNamespace
        Bns = SimpleNamespace(strips=st, n=n)
        sb, steps = shipped_bands(Bns, L, thin)
        # word of the shipped replay is the final node word; compare (k0, len, word)
        same_bounds = [(k0, l, wd) for (k0, l, _d, wd) in res["band_list"]] == sb
        # band word bytes the seal reads (sum over bands of len(word)), inline / LONG classes as the seal codes them
        wl = np.array([len(wd) for (_k, _l, _d, wd) in res["band_list"]])
        row = {k: v for k, v in res.items() if k not in ("band_list", "cells_arr")}
        row.update(tag=f"{b[0]}-b{b[1]}", exact_rows=bool(ok), rows_msg=msg, ref_rounds=int(ref[4]),
                   same_band_bounds_as_shipped_replay=bool(same_bounds), shipped_steps=int(steps),
                   bands_literal=int((wl == 0).sum()), bands_inline=int(((wl >= 1) & (wl < 16)).sum()),
                   bands_long=int((wl >= 16).sum()), band_word_bytes=int(wl.sum()),
                   long_word_bytes=int(wl[wl >= 16].sum()), secs=round(time.time() - t0, 2))
        if b[0] == "x1":
            cc = costs[b[1]]
            row["prod_bands"] = int(cc["bands"]); row["prod_steps"] = int(cc["steps"])
            row["prod_bands_short"] = int(cc["bands_short"]); row["prod_bands_long"] = int(cc["bands_long"])
            row["prod_put_bytes"] = int(cc["put_bytes"])
        rows.append(row)
        print(json.dumps(row), flush=True)
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out" / "fclw2_adv_captures.json").write_text(json.dumps(rows, indent=1) + "\n")
    for tag in ("x1", "dev"):
        sel = [r for r in rows if r["tag"].startswith(tag)]
        keys = [k for k, v in sel[0].items() if isinstance(v, (int, float)) and not isinstance(v, bool)]
        tot = {k: sum(r[k] for r in sel) for k in keys}
        for k in ("forest_depth_max", "kid_depth_max", "wst_max", "max_seg_iters", "ref_rounds"):
            if k in tot:
                tot[k] = max(r[k] for r in sel)
        print("TOTAL", tag, json.dumps(tot))
        print("  exact rows", all(r["exact_rows"] for r in sel), "same band bounds as shipped replay",
              all(r["same_band_bounds_as_shipped_replay"] for r in sel))


def small_block_inputs(b, L):
    """Strips in absolute coordinates and thin rows from the DSL's pieces (LeanBwt.RankGaps.split)."""
    import dsl
    pieces = dsl.split_pieces(b.runs, b.primary, b.limit)
    n = len(L)
    cnt = np.bincount(L, minlength=256)
    C = np.concatenate([[0], np.cumsum(cnt)])
    seen = np.zeros(256, np.int64)
    strips = []
    thin = np.zeros(n, bool)
    for pos, cbyte, ww, keep in pieces:
        if keep:
            thin[pos:pos + ww] = True
        else:
            strips.append((pos, int(C[cbyte] + seen[cbyte]), ww, cbyte))
        seen[cbyte] += ww
    return np.array(strips, np.int64).reshape(-1, 4), thin, C, cnt


def run_small():
    import tools as T
    stats = dict(blocks=0, m0=0, ok=0, mismatch=0, cyc_strip=0, cyc_kid=0, cyc_walk=0, cyc_kid_without_strip=0,
                 multi_cycle=0, multi_cycle_ok=0, multi_cycle_detected=0)
    examples = {}
    for env, b in T._small():
        stats["blocks"] += 1
        L = np.array([cc for cc, ww in b.runs for _ in range(ww)], np.int64)
        n = len(L)
        strips, thin, C, cntL = small_block_inputs(b, L)
        LF = lf_from_L(L)
        # cycles of LF
        seen = np.zeros(n, bool); ncyc = 0
        for s in range(n):
            if not seen[s]:
                ncyc += 1
                y = s
                while not seen[y]:
                    seen[y] = True; y = LF[y]
        multi = ncyc > 1
        stats["multi_cycle"] += multi
        fstart = np.zeros(n + 1, bool); fstart[C[:-1][cntL > 0]] = True
        try:
            res = fclw2(n, strips, thin, fstart, cap_iter=100_000)
        except Cycle as e:
            kind = str(e)
            key = {"strip-forest": "cyc_strip", "kid-forest": "cyc_kid", "walk-cap": "cyc_walk"}[kind]
            stats[key] += 1
            stats["multi_cycle_detected"] += multi
            if kind == "kid-forest":
                stats["cyc_kid_without_strip"] += 1
                examples.setdefault("kid_cycle_without_strip_cycle", (b.name, list(map(int, L)), b.primary, b.limit))
            continue
        if res["status"] == "m0":
            stats["m0"] += 1
            continue
        bands_ref = env["Bands"][0]
        # FCLW2 per k: (d, word + F byte)
        jr = np.flatnonzero(jrows(n, strips))
        fbyte = np.searchsorted(C, jr, side="right") - 1
        got = []
        for (k0, l, d0, wd) in res["band_list"]:
            for q in range(l):
                got.append((d0 + q, tuple(wd) + (int(fbyte[k0 + q]),)))
        ok = tuple(got) == tuple((int(dd), tuple(int(x) for x in ww)) for dd, ww in bands_ref)
        if ok:
            stats["ok"] += 1
            stats["multi_cycle_ok"] += multi
        else:
            stats["mismatch"] += 1
            examples.setdefault("mismatch", (b.name, list(map(int, L)), b.primary, b.limit, got[:6],
                                             [(int(dd), tuple(ww)) for dd, ww in bands_ref][:6], multi))
            if multi:
                examples.setdefault("mismatch_multi", (b.name, list(map(int, L)), b.primary, b.limit))
    print(json.dumps(stats))
    print(json.dumps({k: v for k, v in examples.items()}, default=str)[:3000])
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out" / "fclw2_adv_small.json").write_text(json.dumps(dict(stats=stats, examples=examples), default=str,
                                                                 indent=1) + "\n")


def bwt_cyclic(s):
    """BWT of the cyclic rotations of bytes s (prefix doubling); returns (L, primary)."""
    a = np.frombuffer(s, np.uint8).astype(np.int64)
    n = len(a)
    rank = a.copy()
    k = 1
    while True:
        key = rank * (n + 1) + rank[(np.arange(n) + k) % n]
        order = np.argsort(key, kind="stable")
        ks = key[order]
        newr = np.empty(n, np.int64)
        newr[order] = np.concatenate([[0], np.cumsum(ks[1:] != ks[:-1])])
        if k >= n or newr.max() == n - 1:
            rank = newr
            break
        rank = newr
        k *= 2
    order = np.argsort(rank, kind="stable")
    L = a[(order - 1) % n]
    p = int(np.flatnonzero(order == 0)[0])
    return L.astype(np.uint8), p


def strips_limit16(L, p, limit=16):
    n = len(L)
    cnt = np.bincount(L, minlength=256)
    at = np.concatenate([[0], np.cumsum(cnt)[:-1]]).astype(np.int64)
    chg = np.flatnonzero(np.diff(L.astype(np.int16))) + 1
    starts = np.concatenate([[0], chg]); ends = np.concatenate([chg, [n]])
    v = []
    for i, j in zip(starts.tolist(), ends.tolist()):
        cb = int(L[i]); ww = j - i; t = int(at[cb]); at[cb] += ww
        if ww > limit:
            if i <= p < j:
                kk = p - i
                if kk > 0:
                    v.append((i, t, kk, cb))
                if kk + 1 < ww:
                    v.append((p + 1, t + kk + 1, ww - kk - 1, cb))
            else:
                v.append((i, t, ww, cb))
    return np.array(v, np.int64).reshape(-1, 4)


def run_synth():
    rng = np.random.default_rng(20261224)
    cases = []
    cases.append(("periodic ab x4000", b"ab" * 4000))
    cases.append(("periodic abc x3000", b"abc" * 3000))
    cases.append(("ab x4000 + tail", b"ab" * 4000 + b"xyzzy"))
    cases.append(("(ab)^2000 c (ab)^2000 d", b"ab" * 2000 + b"c" + b"ab" * 2000 + b"d"))
    cases.append(("aaaa\\xfb x2000 (RLE1-like)", b"aaaa\xfb" * 2000 + b"q"))
    cases.append(("random 8-letter 20000", bytes(rng.integers(97, 105, 20000, dtype=np.uint8))))
    base = bytes(rng.integers(97, 101, 300, dtype=np.uint8))
    cases.append(("random-300 repeated x30 + tail", base * 30 + b"!"))
    cases.append(("random-300 repeated x30 (exact periodic)", base * 30))
    cases.append(("abcd...: 1000-copies of 'abcabd'", b"abcabd" * 1000 + b"e"))
    for name, s in cases:
        L, p = bwt_cyclic(s)
        n = len(L)
        st = strips_limit16(L, p)
        thin = np.ones(n, bool)
        for f, _t, ww, _c in st.tolist():
            thin[f:f + ww] = False
        cntL = np.bincount(L, minlength=256)
        C = np.concatenate([[0], np.cumsum(cntL)])
        fstart = np.zeros(n + 1, bool); fstart[C[:-1][cntL > 0]] = True
        LF = lf_from_L(L)
        seen = np.zeros(n, bool); ncyc = 0
        for s0 in range(n):
            if not seen[s0]:
                ncyc += 1
                y = s0
                while not seen[y]:
                    seen[y] = True; y = LF[y]
        row = dict(case=name, n=n, ns=len(st), m=int(thin.sum()), lf_cycles=ncyc,
                   widest=int(st[:, 2].max()) if len(st) else 0)
        try:
            res = fclw2(n, st, thin, fstart, cap_iter=5_000_000)
            if res["status"] == "m0":
                row["status"] = "m0 (fallback)"
            else:
                J = jrows(n, st)
                ref = reference_rows(L, thin, J)
                ok, msg = check_rows(res, ref)
                from types import SimpleNamespace
                sb, steps = shipped_bands(SimpleNamespace(strips=st, n=n), L, thin)
                same = [(k0, l, wd) for (k0, l, _d, wd) in res["band_list"]] == sb
                row.update(status="ok", exact_rows=ok, msg=msg, same_bounds=same, shipped_steps=steps,
                           **{k: res[k] for k in ("roots", "kids", "dom_kids", "locates", "jumps", "segments",
                                                  "splits", "bands", "kid_depth_max", "wst_bytes", "wst_max",
                                                  "fw_bytes", "jump_word_bytes", "forest_depth_max",
                                                  "max_seg_iters")})
        except Cycle as e:
            row["status"] = f"cycle detected: {e} (fallback)"
        print(json.dumps(row), flush=True)


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else "captures"
    {"captures": run_captures, "small": run_small, "synth": run_synth}[what]()
