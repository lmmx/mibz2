#!/usr/bin/env python3
"""Independent exhaustive exactness check of R4 word-dag's forward same-past tower (FT).  Checker's own code.

For EVERY string L over a small alphabet up to length N (valid BWTs, periodic BWTs and malformed multi-cycle
columns), EVERY primary p and LIMIT in LIMITS (small, so that thick strips exist):

  setup(L, p, LIMIT)  from runs + p only: components (maximal R-blocks; thick runs split at p), LF bases
                      C[c] + occ (no psi/sa/T), F-segments = strip images + roots (maximal J-blocks in one F
                      bucket, I-start = #J rows before), asserted to tile [0, n).  fn flags (strip rows inside
                      ONE F-segment) and fn chains WITH a cycle guard; also reports whether the inventor's
                      unguarded chain loop (wdag.py:381-387) would run forever (an fn cycle exists).
  ft(...)             forward tower, DFS: R-block pieces -> overlap with root = band; overlap with LF(S) = child
                      translated into S (psi on LF(S) is the translation onto S), byte(S) appended.
  bt(...)             my backward tower (R2's construction) for an FT == BT comparison.
  oracle BF           brute force from psi (stable argsort): for each R row x, its first-return word, I-rank of
                      Psi_R(x) (rank of Psi_R(x) in R by (L, row)), and the full segment-path signature; bands =
                      maximal D-runs of equal signature.
  oracle O            Open's sealed bands: R2 checker's open_sealed_breaks (dsl.py arena = Lean RankGaps mirror +
                      right-end elimination replay + seal), imported read-only.  D-break sets compared.
  oracle W            decode from FT bands + per-byte thin queue (Q order), tour from the mark until it closes,
                      closure semantics (W^inf cut at n) == bzip2 reference n-step walk from p.
Usage: exh_ft.py ALPHABET N [LIMITS comma-separated]   e.g.  exh_ft.py ab 10 0,1,2,3,4
"""
import itertools
import json
import sys
import time

sys.dont_write_bytecode = True  # never write into other participants' directories
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R2/checks/cut-orbit-bands")
import exh as R2X  # noqa: E402  (read-only: open_sealed_breaks only)


def runs(L):
    out = []
    i, n = 0, len(L)
    while i < n:
        j = i + 1
        while j < n and L[j] == L[i]:
            j += 1
        out.append((i, L[i], j - i))
        i = j
    return out


def setup(L, p, limit):
    n = len(L)
    rs = runs(L)
    cnt = {}
    for _s, c, w in rs:
        cnt[c] = cnt.get(c, 0) + w
    C, acc = {}, 0
    for c in sorted(cnt):
        C[c] = acc
        acc += cnt[c]
    R = [False] * n
    occ = {}
    lfrow = [0] * n  # LF of every row from run counts (C[c] + occ), used for strip bases only
    for s, c, w in rs:
        base = C[c] + occ.get(c, 0)
        occ[c] = occ.get(c, 0) + w
        for i in range(w):
            lfrow[s + i] = base + i
            R[s + i] = w <= limit
    R[p] = True
    # components: maximal runs of R rows; thick rows grouped by (run, side of p)
    comps = []  # [start, end, isR, byte, lfbase, Dstart]
    D = 0
    i = 0
    runid = [0] * n
    for k, (s, c, w) in enumerate(rs):
        for t in range(s, s + w):
            runid[t] = k
    while i < n:
        j = i + 1
        if R[i]:
            while j < n and R[j]:
                j += 1
            comps.append([i, j, True, L[i], None, D])
            D += j - i
        else:
            while j < n and (not R[j]) and runid[j] == runid[i]:
                j += 1
            comps.append([i, j, False, L[i], lfrow[i], None])
        i = j
    m = D
    # F-segments: strip images and roots
    imgs = sorted((cp[4], cp[4] + cp[1] - cp[0], ci) for ci, cp in enumerate(comps) if not cp[2])
    inimg = [False] * n
    for a, b, _ci in imgs:
        for y in range(a, b):
            inimg[y] = True
    fbyte = [None] * n
    for c in C:
        for y in range(C[c], C[c] + cnt[c]):
            fbyte[y] = c
    segs = []  # [start, end, isroot, byte, target(strip comp idx) or I-start]
    for a, b, ci in imgs:
        segs.append([a, b, False, comps[ci][3], ci])
    y, Icnt = 0, 0
    roots = []
    while y < n:
        if inimg[y]:
            y += 1
            continue
        z = y + 1
        while z < n and (not inimg[z]) and fbyte[z] == fbyte[y]:
            z += 1
        roots.append([y, z, True, fbyte[y], None])
        y = z
    roots.sort()
    for rt in roots:
        rt[4] = Icnt
        Icnt += rt[1] - rt[0]
    segs += roots
    segs.sort()
    # tiling assertion
    pos = 0
    for sg in segs:
        assert sg[0] == pos and sg[1] > sg[0]
        pos = sg[1]
    assert pos == n and Icnt == m
    seg_starts = [sg[0] for sg in segs]
    comp_starts = [cp[0] for cp in comps]
    return dict(n=n, R=R, comps=comps, segs=segs, seg_starts=seg_starts, comp_starts=comp_starts, m=m, C=C,
                cnt=cnt)


def locate(starts, y):
    lo, hi = 0, len(starts) - 1
    while lo < hi:
        mid = (lo + hi + 1) // 2
        if starts[mid] <= y:
            lo = mid
        else:
            hi = mid - 1
    return lo


def overlaps(starts, ends, a, w):
    k = locate(starts, a)
    out = []
    e = a + w
    while a < e:
        oe = min(e, ends[k])
        out.append((k, a, oe))
        a = oe
        k += 1
    return out


def fn_info(S):
    """fn flags and chains; cycle detection (would the unguarded loop of wdag.py:381-387 hang?)"""
    comps, segs = S["comps"], S["segs"]
    ss = S["seg_starts"]
    se = [sg[1] for sg in segs]
    fn = {}
    nxt = {}
    for ci, cp in enumerate(comps):
        if cp[2]:
            continue
        ov = overlaps(ss, se, cp[0], cp[1] - cp[0])
        if len(ov) == 1:
            sg = segs[ov[0][0]]
            fn[ci] = True
            nxt[ci] = None if sg[2] else sg[4]  # None = root exit
        else:
            fn[ci] = False
    # chain lengths with a cycle guard
    cyc = False
    chain_len = {}
    for ci in fn:
        if not fn[ci]:
            continue
        seen = set()
        cur, ln = ci, 0
        while cur is not None and fn.get(cur, False):
            if cur in seen:
                cyc = True
                break
            seen.add(cur)
            ln += 1
            cur = nxt[cur]
        chain_len[ci] = ln
    return fn, nxt, cyc, chain_len


def ft(S):
    comps, segs = S["comps"], S["segs"]
    ss = S["seg_starts"]
    se = [sg[1] for sg in segs]
    bands = []
    stack = []
    for cp in comps:
        if cp[2]:
            stack.append((cp[0], cp[1] - cp[0], cp[5], ()))
    steps = 0
    while stack:
        a, w, D, pre = stack.pop()
        for k, os_, oe in overlaps(ss, se, a, w):
            sg = segs[k]
            word = pre + (sg[3],)
            if sg[2]:
                bands.append((D + os_ - a, sg[4] + os_ - sg[0], oe - os_, word))
            else:
                tgt = comps[sg[4]][0]
                stack.append((tgt + os_ - sg[0], oe - os_, D + os_ - a, word))
                steps += 1
                if steps > 10 * S["n"] * S["n"] + 100:
                    raise RuntimeError("FT did not terminate")
    bands.sort()
    return bands


def bt(S):
    """my backward tower (R2's construction): roots -> components in row order; band at R-block overlap"""
    comps, segs = S["comps"], S["segs"]
    cs = S["comp_starts"]
    ce = [cp[1] for cp in comps]
    bands = []
    stack = []
    for sg in segs:
        if sg[2]:
            stack.append((sg[0], sg[1] - sg[0], sg[4], (sg[3],)))
    while stack:
        f, w, I, suf = stack.pop()
        for k, os_, oe in overlaps(cs, ce, f, w):
            cp = comps[k]
            if cp[2]:
                bands.append((cp[5] + os_ - cp[0], I + os_ - f, oe - os_, suf))
            else:
                stack.append((cp[4] + os_ - cp[0], oe - os_, I + os_ - f, (cp[3],) + suf))
    bands.sort()
    return bands


def brute(L, p, S):
    """first-return partition from psi; signature = (R-block, strips on the path, root); maximal D runs"""
    n = len(L)
    psi = sorted(range(n), key=lambda i: (L[i], i))  # psi[j] = L-row of F-row j (stable)
    F = [L[i] for i in psi]
    R = S["R"]
    Rrows = [x for x in range(n) if R[x]]
    Dof = {x: d for d, x in enumerate(Rrows)}
    qorder = sorted(Rrows, key=lambda x: (L[x], x))
    qrank = {x: i for i, x in enumerate(qorder)}
    comps, segs = S["comps"], S["segs"]
    cs = S["comp_starts"]
    ss = S["seg_starts"]
    sigs, info = [], []
    for x in Rrows:
        sig = [locate(cs, x)]
        word = [F[x]]
        y = x
        while not R[psi[y]]:
            y = psi[y]
            sig.append(locate(cs, y))
            word.append(F[y])
        sig.append(locate(ss, y))  # root containing the last row
        x1 = psi[y]
        sigs.append(tuple(sig))
        info.append((qrank[x1], tuple(word)))
    bands = []
    d = 0
    m = len(Rrows)
    while d < m:
        e = d + 1
        while e < m and sigs[e] == sigs[d]:
            assert info[e][0] == info[e - 1][0] + 1 and info[e][1] == info[d][1]
            e += 1
        bands.append((d, info[d][0], e - d, info[d][1]))
        d = e
    return bands, psi, F, Rrows, qorder, Dof


def decode(bands, n, p, Rrows, qorder, Dof):
    m = len(Rrows)
    word_of = [None] * m
    succ = [None] * m
    for D, I, w, word in bands:
        for i in range(w):
            word_of[D + i] = word
            succ[D + i] = Dof[qorder[I + i]]
    d0 = Dof[p]
    out = []
    d = d0
    for _ in range(m + 1):
        out.extend(word_of[d])
        d = succ[d]
        if d == d0:
            break
    else:
        return None
    W = out
    reps = -(-n // len(W))
    return (W * reps)[:n], len(W)


def ref_walk(psi, F, p, n):
    out, x = [], p
    for _ in range(n):
        out.append(F[x])
        x = psi[x]
    return out


def main():
    alph = sys.argv[1] if len(sys.argv) > 1 else "ab"
    N = int(sys.argv[2]) if len(sys.argv) > 2 else 8
    limits = [int(x) for x in (sys.argv[3] if len(sys.argv) > 3 else "0,1,2,3,4").split(",")]
    t0 = time.time()
    st = dict(cases=0, single_cycle=0, with_strips=0, periodic_g_gt1=0, multi_cycle=0, fn_cycle=0,
              fn_cycle_single=0, ft_eq_bt=0, ft_eq_brute=0, ft_eq_open=0, decode_ok=0, closure_short=0,
              closure_nondividing=0, p_in_thick=0, fail=[])
    from math import gcd
    for n in range(1, N + 1):
        for Lt in itertools.product(alph, repeat=n):
            L = [ord(c) for c in Lt]
            g = 0
            for _s, _c, w in runs(L):
                g = gcd(g, w)
            for p in range(n):
                for limit in limits:
                    st["cases"] += 1
                    S = setup(L, p, limit)
                    fn, nxt, cyc, chain_len = fn_info(S)
                    has_strips = any(not cp[2] for cp in S["comps"])
                    st["with_strips"] += has_strips
                    st["fn_cycle"] += cyc
                    p_thick = any((not cp[2]) for cp in S["comps"]) and \
                        any(s <= p < s + w and w > limit for s, _c, w in runs(L))
                    st["p_in_thick"] += p_thick
                    bf, psi, F, Rrows, qorder, Dof = brute(L, p, S)
                    # cycle count of psi
                    seen = [False] * n
                    ncyc = 0
                    for x in range(n):
                        if not seen[x]:
                            ncyc += 1
                            y = x
                            while not seen[y]:
                                seen[y] = True
                                y = psi[y]
                    st["single_cycle"] += ncyc == 1
                    st["multi_cycle"] += ncyc > 1
                    st["fn_cycle_single"] += cyc and ncyc == 1
                    st["periodic_g_gt1"] += g > 1
                    fb = ft(S)
                    bb = bt(S)
                    ok_bt = fb == bb
                    ok_bf = fb == bf
                    brk, nb_open, m_open = R2X.open_sealed_breaks(L, p, limit)
                    ok_open = (set(b[0] for b in fb) == brk) and len(fb) == nb_open and m_open == S["m"]
                    dec = decode(fb, n, p, Rrows, qorder, Dof)
                    ref = ref_walk(psi, F, p, n)
                    ok_dec = dec is not None and dec[0] == ref
                    if dec is not None and dec[1] < n:
                        st["closure_short"] += 1
                        if n % dec[1]:
                            st["closure_nondividing"] += 1
                    st["ft_eq_bt"] += ok_bt
                    st["ft_eq_brute"] += ok_bf
                    st["ft_eq_open"] += ok_open
                    st["decode_ok"] += ok_dec
                    if not (ok_bt and ok_bf and ok_open and ok_dec) and len(st["fail"]) < 10:
                        st["fail"].append(["".join(Lt), p, limit, ok_bt, ok_bf, ok_open, ok_dec])
    st["secs"] = round(time.time() - t0, 1)
    st["alphabet"], st["N"], st["limits"] = alph, N, limits
    print(json.dumps(st))


if __name__ == "__main__":
    main()
