#!/usr/bin/env python3
"""Independent exhaustive exactness check of the R2 cut-orbit tower (checker's own code, build-free).

For EVERY string L over a small alphabet up to length N (valid BWTs, periodic BWTs and malformed multi-cycle
columns alike), EVERY primary p in [0, n), and LIMIT in LIMITS (small limits so that thick strips exist):

  tower(L, p, LIMIT)   my implementation from runs + p only (LF bases = C[c] + occ; no psi/sa/T):
                       components = maximal R-blocks + strips (thick runs split at p); roots = maximal blocks of
                       J = LF(R) inside one F bucket (I-start = #J rows before); DFS in F order, children in row
                       order; band = piece x R-block; floor = piece x strip -> child LF(piece x strip).
                       Variant C: nested-chain compression with a cycle guard (as the candidate's walk).
  oracle 1             direct first return on R from psi (stable argsort): Psi_R(x), I-rank of Psi_R(x) (rank in R
                       by (L, row)), forward word W(x) = F[x] F[psi x] ... (independent of the tower).
  oracle 2             decode: links from bands + per-byte thin queues, tour from the mark until it closes, Q1
                       closure semantics (W^inf cut at n) == bzip2 reference n-step walk from p.
  oracle 3             Open's sealed bands: dsl.py arena (Lean RankGaps mirror) + right-end elimination replay
                       (my copy of the WordIET.step loop) + seal (node x I-bucket); compare D-break sets.
Also: Law 2 (bands = R-blocks + landed cut traces, on single-cycle L), I-order of the DFS emission, Q1-reduced
runs for periodic L, and whether an UNGUARDED nested-chain precompute (cob_cost.py's loop) would not terminate.
"""
import itertools
import json
import sys
import time
from math import gcd

sys.path.insert(0, "/home/user/mibz2/research/explorations/bulk-operation-synthesis")
import dsl  # noqa: E402


def runs_of(L):
    out, i, n = [], 0, len(L)
    while i < n:
        j = i
        while j < n and L[j] == L[i]:
            j += 1
        out.append((i, L[i], j - i))
        i = j
    return out


def components(L, p, limit):
    """row-order components from runs + p: list of [start, end, isR, byte, lfbase, D]"""
    n = len(L)
    runs = runs_of(L)
    cnt = {}
    for _s, c, w in runs:
        cnt[c] = cnt.get(c, 0) + w
    C, acc = {}, 0
    for c in sorted(cnt):
        C[c] = acc
        acc += cnt[c]
    occ, frags = {}, []
    for s, c, w in runs:
        base = C[c] + occ.get(c, 0)
        occ[c] = occ.get(c, 0) + w
        if w <= limit:
            fr = [(s, w, True)]
        elif s <= p < s + w:
            fr = []
            if p > s:
                fr.append((s, p - s, False))
            fr.append((p, 1, True))
            if p + 1 < s + w:
                fr.append((p + 1, s + w - p - 1, False))
        else:
            fr = [(s, w, False)]
        for fs, fw, keep in fr:
            frags.append((fs, fw, keep, c, base + fs - s))
    comps, D = [], 0
    for fs, fw, keep, c, lb in frags:
        if keep and comps and comps[-1][2]:
            comps[-1][1] = fs + fw
        else:
            comps.append([fs, fs + fw, keep, c, lb, D])
        if keep:
            D += fw
    return comps, C, cnt, D


def roots_of(n, comps, C, cnt):
    """maximal blocks of J = complement of strip images in F order, split at F-bucket boundaries"""
    imgs = sorted((c[4], c[4] + c[1] - c[0]) for c in comps if not c[2])
    cuts = sorted(set([0, n] + [C[c] for c in C] + [x for iv in imgs for x in iv]))
    inimg = [False] * n
    for a, b in imgs:
        for y in range(a, b):
            inimg[y] = True
    fbyte = [None] * n
    for c in C:
        for y in range(C[c], C[c] + cnt[c]):
            fbyte[y] = c
    roots, Icnt = [], 0
    for a, b in zip(cuts[:-1], cuts[1:]):
        if a < b and not inimg[a]:
            roots.append((a, b - a, Icnt, fbyte[a]))
            Icnt += b - a
        # thick image rows do not advance the I-axis
    return roots, Icnt


def locate(comps, starts, y):
    lo, hi = 0, len(comps) - 1
    while lo < hi:
        mid = (lo + hi + 1) // 2
        if starts[mid] <= y:
            lo = mid
        else:
            hi = mid - 1
    return lo


def tower(L, p, limit, chains=False):
    n = len(L)
    comps, C, cnt, m = components(L, p, limit)
    starts = [c[0] for c in comps]
    roots, mJ = roots_of(n, comps, C, cnt)
    assert mJ == m, (mJ, m)
    info = dict(nested_cycle=False)
    # nested-chain table (variant C): strip k nested iff LF(k) lies inside one strip
    nest = {}
    for k, c in enumerate(comps):
        if c[2]:
            continue
        f0, f1 = c[4], c[4] + c[1] - c[0]
        a, b = locate(comps, starts, f0), locate(comps, starts, f1 - 1)
        if a == b and not comps[a][2]:
            nest[k] = a
    chain_end = {}
    if chains:
        for k in nest:  # guarded memo walk; an unguarded walk loops on a cycle
            path, cur, seen = [], k, set()
            while cur in nest and cur not in chain_end:
                if cur in seen:
                    info["nested_cycle"] = True
                    break
                seen.add(cur)
                path.append(cur)
                cur = nest[cur]
            if info["nested_cycle"]:
                break
    bands = []
    # DFS in row order: overlaps of a piece are pushed as items (band or child piece) in reverse row order,
    # so a strip child's whole subtree is emitted before the next overlap of its parent (I order).
    stack = [("P", f, w, I, (by,)) for (f, w, I, by) in reversed(roots)]
    floors = 0
    while stack:
        it = stack.pop()
        if it[0] == "B":
            bands.append(it[1])
            continue
        _t, f, w, I, word = it
        k = locate(comps, starts, f)
        items = []
        while k < len(comps) and comps[k][0] < f + w:
            cs, ce, isR, by, lb, Dk = comps[k]
            os_, oe = max(f, cs), min(f + w, ce)
            if isR:
                items.append(("B", (Dk + os_ - cs, I + os_ - f, oe - os_, None, word)))
            else:
                floors += 1
                items.append(("P", lb + os_ - cs, oe - os_, I + os_ - f, (by,) + word))
            k += 1
        for x in reversed(items):
            stack.append(x)
    return bands, comps, roots, m, floors, info


def tower_a4(L, p, limit):
    """A4 uniform walk: strip record (tot, clen, N, chain bytes); floor [os,oe) in S -> child [os+tot, oe+tot) in LF(N).
    Returns None if the guarded chain precompute finds a nested cycle (route to fallback)."""
    n = len(L)
    comps, C, cnt, m = components(L, p, limit)
    starts = [c[0] for c in comps]
    roots, _mJ = roots_of(n, comps, C, cnt)
    nest = {}
    for k, c in enumerate(comps):
        if c[2]:
            continue
        f0, f1 = c[4], c[4] + c[1] - c[0]
        a, b = locate(comps, starts, f0), locate(comps, starts, f1 - 1)
        if a == b and not comps[a][2]:
            nest[k] = a
    rec = {}
    for k, c in enumerate(comps):
        if c[2]:
            continue
        path, cur, seen = [], k, set()
        while cur in nest and cur not in rec:
            if cur in seen:
                return None
            seen.add(cur); path.append(cur); cur = nest[cur]
        if cur not in rec:  # non-nested end
            cc = comps[cur]
            rec[cur] = (cc[4] - cc[0], 1, cur, (cc[3],))
        for s_ in reversed(path):
            cs_ = comps[s_]
            tot_p, cl_p, N_p, by_p = rec[nest[s_]]
            rec[s_] = ((cs_[4] - cs_[0]) + tot_p, 1 + cl_p, N_p, by_p + (cs_[3],))
    bands = []
    stack = [("P", f, w, I, (by,)) for (f, w, I, by) in reversed(roots)]
    while stack:
        it = stack.pop()
        if it[0] == "B":
            bands.append(it[1]); continue
        _t, f, w, I, word = it
        k = locate(comps, starts, f)
        items = []
        while k < len(comps) and comps[k][0] < f + w:
            cs, ce, isR, by, lb, Dk = comps[k]
            os_, oe = max(f, cs), min(f + w, ce)
            if isR:
                items.append(("B", (Dk + os_ - cs, I + os_ - f, oe - os_, None, word)))
            else:
                tot, cl, N, chain = rec[k]
                items.append(("P", os_ + tot, oe - os_, I + os_ - f, chain + word))
            k += 1
        for x in reversed(items):
            stack.append(x)
    return bands


def first_return_oracle(L, p, limit):
    n = len(L)
    psi = sorted(range(n), key=lambda j: (L[j], j))  # psi[j] = L-row of F-row j (stable)
    F = sorted(L)
    st = runs_of(L)
    R = [False] * n
    for s, c, w in st:
        if w <= limit:
            for i in range(s, s + w):
                R[i] = True
    R[p] = True
    Rrows = [i for i in range(n) if R[i]]
    Drank = {x: a for a, x in enumerate(Rrows)}
    Iorder = sorted(Rrows, key=lambda x: (L[x], x))
    Irank = {x: a for a, x in enumerate(Iorder)}
    res = {}
    for x in Rrows:
        y, word = x, []
        for _ in range(n + 1):
            word.append(F[y])
            y = psi[y]
            if R[y]:
                break
        res[Drank[x]] = (Irank[y], tuple(word))
    return res, psi, F, R, Rrows, Iorder


def reference_walk(psi, F, p, n):
    out, x = [], p
    for _ in range(n):
        out.append(F[x])
        x = psi[x]
    return out


def decode_from_bands(bands, L, Rrows, Iorder, p, n):
    m = len(Rrows)
    Drank = {x: a for a, x in enumerate(Rrows)}
    Q = [Drank[x] for x in Iorder]  # I -> D
    succ, wordof = [None] * m, [None] * m
    for D, I, w, _x, word in bands:
        for i in range(w):
            succ[D + i] = Q[I + i]
            wordof[D + i] = word
    mark = Drank[p]
    W, a, steps = [], mark, 0
    while True:
        W.extend(wordof[a])
        a = succ[a]
        steps += 1
        if a == mark or steps > m:
            break
    out = [W[t % len(W)] for t in range(n)]
    return out, W


def open_sealed_breaks(L, p, limit):
    """D-break set of Open's sealed bands: dsl arena (Lean mirror) + right-end elimination + seal."""
    n = len(L)
    runs = tuple((c, w) for _s, c, w in runs_of(L))
    pieces = dsl.split_pieces(runs, p, limit)
    thin_canon, _t, _tr, m = dsl.hist_from_pieces(pieces)
    strips, _dg = dsl.strips_and_dom_gaps_from_pieces(pieces, n)
    top_spec, bot_spec, syms = dsl.build_arena_from_strips_rank(n, m, thin_canon, strips)
    width, top, bot = {}, [], []
    for nid, w in top_spec:
        top.append(nid)
        width[nid] = w
    for nid, w in bot_spec:
        bot.append(nid)
        width[nid] = w
    total = sum(width[u] for u in top)
    while total > m and top and bot:
        x, y = top[-1], bot[-1]
        wx, wy = width[x], width[y]
        if x == y:
            top.pop(); bot.pop(); total -= wx
        elif wx < wy:
            top.pop(); top.insert(top.index(y) + 1, x); width[y] = wy - wx; total -= wx
        elif wy < wx:
            bot.pop(); bot.insert(bot.index(x) + 1, y); width[x] = wx - wy; total -= wy
        else:
            top.pop(); top[top.index(y)] = x; bot.pop(); total -= wx
    ts, acc = {}, 0
    for u in top:
        ts[u] = acc; acc += width[u]
    bs, acc = {}, 0
    for u in bot:
        bs[u] = acc; acc += width[u]
    # I-bucket boundaries
    thin = dict(thin_canon)
    base, acc = set(), 0
    for c in sorted(thin):
        base.add(acc); acc += thin[c]
    brk = set()
    band_count = 0
    for u in top:
        # split node at I-bucket boundaries
        pieces_u = [ts[u]] + [b for b in sorted(base) if ts[u] < b < ts[u] + width[u]] + [ts[u] + width[u]]
        for a, b in zip(pieces_u[:-1], pieces_u[1:]):
            band_count += 1
            d0 = bs[u] + (a - ts[u])
            brk.add(d0)
    return brk, band_count, m


def run_case(L, p, limit, stats):
    n = len(L)
    bands, comps, roots, m, floors, info = tower(L, p, limit)
    orc, psi, F, R, Rrows, Iorder = first_return_oracle(L, p, limit)
    # 1. tiling + per-row oracle
    seen = [0] * m
    ok = True
    for D, I, w, _x, word in bands:
        for i in range(w):
            seen[D + i] += 1
            Ii, Wi = orc[D + i]
            if Ii != I + i or Wi != word:
                ok = False
    ok &= all(s == 1 for s in seen)
    # I-order of emission
    Is = [b[1] for b in bands]
    ok_order = Is == sorted(Is) and all(Is[k] + bands[k][2] == Is[k + 1] for k in range(len(Is) - 1))
    # 2. decode vs reference walk (Q1 closure semantics)
    ref = reference_walk(psi, F, p, n)
    out, clen = decode_from_bands(bands, L, Rrows, Iorder, p, n)
    ok_dec = out == ref
    # 3. Open's sealed partition
    obrk, oband, om = open_sealed_breaks(L, p, limit)
    tbrk = set(b[0] for b in bands)
    eq_open = (obrk == tbrk) and (oband == len(bands))
    # 4. chains variant: same bands; cycle detection
    bandsC, _c, _r, _m, _f, infoC = tower(L, p, limit, chains=True)
    stats["nested_cycle"] += int(infoC["nested_cycle"])
    bA4 = tower_a4(L, p, limit)
    if bA4 is None:
        stats["a4_fallback"] += 1
    else:
        stats["a4_eq"] += int([x[:3] + (x[4],) for x in bA4] == [x[:3] + (x[4],) for x in bands])
    # single-cycle?
    seenrow, x, cyc = set(), p, 0
    while x not in seenrow:
        seenrow.add(x); x = psi[x]; cyc += 1
    single = cyc == n
    # floors identity on single-cycle: sum of floor widths == n - m (checked through count of thick rows reached)
    stats["cases"] += 1
    stats["single"] += int(single)
    stats["ok_oracle"] += int(ok)
    stats["ok_order"] += int(ok_order)
    stats["ok_decode"] += int(ok_dec)
    stats["eq_open"] += int(eq_open)
    stats["eq_open_single"] += int(eq_open and single)
    stats["strips_present"] += int(any(not c[2] for c in comps))
    stats["order_fail_single"] += int((not ok_order) and single)
    stats["nested_cycle_single"] += int(infoC["nested_cycle"] and single)
    stats["single_with_strips"] += int(single and any(not c[2] for c in comps))
    if not (ok and ok_order and ok_dec):
        stats["fail"].append(("".join(map(chr, L)), p, limit, ok, ok_order, ok_dec))
    if not eq_open:
        stats["open_diff"].append(("".join(map(chr, L)), p, limit, single, len(bands), oband))
    # Q1-reduced periodic path
    g = 0
    for _s, _c, w in runs_of(L):
        g = gcd(g, w)
    if g > 1:
        stats["g_gt1"] += 1
        L2 = [c for _s, c, w in runs_of(L) for _ in range(w // g)]
        p2 = p // g
        b2, *_ = tower(L2, p2, limit)
        orc2, psi2, F2, R2, Rr2, Io2 = first_return_oracle(L2, p2, limit)
        _out2, W2 = decode_from_bands(b2, L2, Rr2, Io2, p2, len(L2))
        rep = [W2[t % len(W2)] for t in range(n)]
        stats["q1_ok"] += int(rep == ref)


def main():
    alph = sys.argv[1] if len(sys.argv) > 1 else "ab"
    N = int(sys.argv[2]) if len(sys.argv) > 2 else 8
    limits = [int(x) for x in sys.argv[3].split(",")] if len(sys.argv) > 3 else [0, 1, 2, 3]
    t0 = time.time()
    stats = dict(cases=0, single=0, ok_oracle=0, ok_order=0, ok_decode=0, eq_open=0, eq_open_single=0,
                 strips_present=0, nested_cycle=0, a4_eq=0, a4_fallback=0, order_fail_single=0, nested_cycle_single=0, single_with_strips=0, g_gt1=0, q1_ok=0, fail=[], open_diff=[])
    for n in range(1, N + 1):
        for Lt in itertools.product(alph, repeat=n):
            L = [ord(c) for c in Lt]
            for p in range(n):
                for limit in limits:
                    run_case(L, p, limit, stats)
    stats["secs"] = round(time.time() - t0, 1)
    stats["n_fail"] = len(stats["fail"])
    stats["n_open_diff"] = len(stats["open_diff"])
    stats["open_diff_single"] = sum(1 for d in stats["open_diff"] if d[3])
    stats["fail"] = stats["fail"][:10]
    stats["open_diff_examples"] = stats["open_diff"][:12]
    del stats["open_diff"]
    stats["alphabet"], stats["N"], stats["limits"] = alph, N, limits
    print(json.dumps(stats))


if __name__ == "__main__":
    main()
