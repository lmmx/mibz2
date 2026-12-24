"""Exhaustive small-block check of the group-motion laws and of the executable V5-D mechanism.

  python3 small.py SIGMA NMAX [L0] [LIMITS]     e.g. python3 small.py 2 12 2 1,2,16

Every string T over SIGMA letters of length 2..NMAX (hence every rotation = every origPtr of every cyclic class)
is BWT'd with bzip2's convention (cyclic rotations, ties in index order), then:
  * primitive T: laws G1, G3, G4 (brk formula vs explicit adjacency; within depth and at lcp+1), the bound
    brk <= lcp+1, G6 (piece formula, every maximal LCP interval and level < l), G7 (rigid pieces at levels
    1..l-1 lie in one maximal L-run; retention uniform except the primary row);
    V5-D: openmirror (decoder-legal) tour == T, A1 parse (L0), D-space pre-pass + COPY main pass: output == T,
    tracked D-ranks == oracle, for every LIMIT in LIMITS;
  * periodic T = u^k: the mirror's single tour from the mark returns early (detected -> Open's fallback), and
    psi(isa[t]) != isa[t+1] somewhere (the time oracle is not a psi orbit), so V5-D is off.
"""
from __future__ import annotations

import itertools
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/checks/group-motion-lcp-check")
import blocks as B  # noqa: E402
import openmirror as OM  # noqa: E402
import v5d  # noqa: E402


def bwt(T):
    n = len(T)
    rots = sorted(range(n), key=lambda i: (T[i:] + T[:i], i))
    sa = np.array(rots, np.int64)
    L = np.array([T[(i - 1) % n] for i in rots], np.uint8)
    isa = np.empty(n, np.int64); isa[sa] = np.arange(n)
    lcp = np.zeros(n, np.int64)
    for k in range(1, n):
        a, b = sa[k - 1], sa[k]
        c = 0
        while c < n and T[(a + c) % n] == T[(b + c) % n]:
            c += 1
        lcp[k] = c
    return L, int(isa[0]), sa, isa, lcp


def primitive(T):
    n = len(T)
    return all(T != T[q:] + T[:q] for q in range(1, n) if n % q == 0)


def laws(T, L, p, sa, isa, lcp, limits, cnt):
    n = len(T)
    psi = np.argsort(L, kind="stable")
    assert all(psi[isa[t]] == isa[(t + 1) % n] for t in range(n))
    head = np.ones(n, bool); head[1:] = L[1:] != L[:-1]
    runid = np.cumsum(head) - 1
    cuts = np.sort(sa[head])
    brk = np.zeros(max(n - 1, 0), np.int64)
    for x in range(n - 1):
        t1 = sa[x + 1]
        nc = [c for c in cuts if c > t1]
        brk[x] = (nc[0] if nc else cuts[0] + n) - t1
    # G4 / bound
    for x in range(n - 1):
        lam = int(lcp[x + 1])
        if lam < 1:
            continue
        cnt["g4_pairs"] += 1
        E = None
        for j in range(1, n + 1):
            if isa[(sa[x + 1] + j) % n] != isa[(sa[x] + j) % n] + 1:
                E = j
                break
        bk = int(brk[x])
        if bk > lam + 1:
            cnt["bound_bad"] += 1
        if bk <= lam:
            if E != bk:
                cnt["g4_within_bad"] += 1
        else:  # bk == lam + 1 (bound)
            if E is not None and E < bk:
                cnt["g4_within_bad"] += 1
            elif E != bk:
                cnt["g4_edge_lcp1"] += 1  # adjacency survives the bucket change at level lcp+1
                if cnt["g4_edge_examples"] < 3:
                    cnt["g4_edge_examples"] += 1
                    cnt.setdefault("examples", []).append(dict(T=bytes(T).decode(), x=x, lcp=lam, brk=bk, E=E))
    # G1: F-interval inside a bucket maps to an interval iff ends in the same maximal L-run
    F = np.sort(L)
    for a in range(n):
        for bb in range(a + 1, n + 1):
            if F[a] != F[bb - 1]:
                break
            img = psi[a:bb]
            contiguous = bool(np.all(np.diff(img) == 1))
            if contiguous != (runid[img[0]] == runid[img[-1]]):
                cnt["g1_bad"] += 1
            cnt["g1_tested"] += 1
    # maximal LCP intervals: G3, G6, G7
    Rs = {lim: open_retained(L, p, lim) for lim in limits}
    for a in range(n):
        for bb in range(a + 2, n + 1):
            inner = lcp[a + 1:bb]
            lmin = int(inner.min())
            if lmin < 1:
                break
            for l in range(1, lmin + 1):
                if lcp[a] >= l or (bb < n and lcp[bb] >= l):
                    continue  # not maximal at depth l
                cnt["g6_groups"] += 1
                t = sa[a:bb]
                for i in range(l):
                    img = isa[(t + i) % n]
                    if not np.all(np.diff(img) > 0):
                        cnt["g3_bad"] += 1
                    pieces = 1 + int(np.count_nonzero(np.diff(img) != 1))
                    if pieces != 1 + int(np.count_nonzero(brk[a:bb - 1] <= i)):
                        cnt["g6_bad"] += 1
                    if i >= 1:
                        # rigid pieces: maximal runs with diff == 1
                        starts = [0] + [k + 1 for k in range(len(img) - 1) if img[k + 1] != img[k] + 1]
                        ends = starts[1:] + [len(img)]
                        for s0, e0 in zip(starts, ends):
                            rows = img[s0:e0]
                            if len(rows) < 2:
                                continue
                            cnt["g7_pieces"] += 1
                            if runid[rows[0]] != runid[rows[-1]]:
                                cnt["g7_run_bad"] += 1
                            for lim, R in Rs.items():
                                rr = R[rows]
                                if rr.any() and not rr.all():
                                    if not (rr.sum() == 1 and p in rows.tolist()):
                                        cnt["g7_ret_bad"] += 1
                                    else:
                                        cnt["g7_primary_exception"] += 1


def open_retained(L, p, limit):
    st, ln, _ = OM.maximal_runs(L)
    keep = np.repeat(ln <= limit, ln)
    keep[p] = True
    return keep


def mechanism(T, L, p, sa, isa, lcp, limits, L0, cnt):
    n = len(T)
    b = B.Block(0, n, p, 0, L, np.frombuffer(bytes(T), np.uint8).copy(), sa.astype(np.uint32), lcp.astype(np.uint32))
    for lim in limits:
        o = OM.build(L, p, lim)
        out, steps = OM.open_chase(o)
        if out != bytes(T) or steps != o["m"]:
            cnt["mirror_bad"] += 1
            continue
        used, pc, aux = v5d.a1_parse(b, o["R"], L0)
        if not used:
            cnt["mech_nogroup"] += 1
            continue
        C = v5d.run_mechanism(b, o, used, aux["isa"])
        cnt["mech_runs"] += 1
        cnt["mech_entries"] += C["entries"]
        cnt["mech_located"] += C["located"]
        cnt["mech_splits"] += C["split_band"] + C["split_diff"]
        cnt["mech_spurious"] += C["pair_splits_spurious"]
        root_copy = o["root"] in [None]  # placeholder
        if not C["out_ok"]:
            cnt["mech_bad"] += 1
            if cnt["mech_bad_examples"] < 5:
                cnt["mech_bad_examples"] += 1
                cnt.setdefault("bad", []).append(dict(T=bytes(T).decode(), limit=lim, out_len=C["out_len"]))
        if C["track_mismatch"]:
            cnt["mech_track_bad"] += 1
        # corner cases exercised
        for g in used:
            if g["mem"][0]["s"] == 0 and g["mem"][0]["f"] == 0:
                cnt["case_leader_at_root"] += 1
            for mm in g["mem"]:
                if (aux["Rc"][mm["s"] + g["l"]] - aux["Rc"][mm["s"] + mm["f"]]) == 1:
                    cnt["case_single_visit"] += 1
        if not o["R"][p] or (np.repeat(OM.maximal_runs(L)[1], OM.maximal_runs(L)[1])[p] > lim):
            cnt["case_primary_in_thick_run"] += 1


def main():
    sigma, nmax = int(sys.argv[1]), int(sys.argv[2])
    L0 = int(sys.argv[3]) if len(sys.argv) > 3 else 2
    limits = tuple(int(v) for v in sys.argv[4].split(",")) if len(sys.argv) > 4 else (1, 2, 16)
    from collections import Counter
    cnt = Counter()
    cnt["examples"] = 0
    del cnt["examples"]
    t0 = time.time()
    alpha = b"abc"[:sigma]
    for n in range(2, nmax + 1):
        for tup in itertools.product(alpha, repeat=n):
            T = bytes(tup)
            L, p, sa, isa, lcp = bwt(T)
            if primitive(T):
                cnt["primitive"] += 1
                laws(T, L, p, sa, isa, lcp, limits, cnt)
                mechanism(T, L, p, sa, isa, lcp, limits, L0, cnt)
            else:
                cnt["periodic"] += 1
                psi = np.argsort(L, kind="stable")
                if all(psi[isa[t]] == isa[(t + 1) % n] for t in range(n)):
                    cnt["periodic_time_is_orbit"] += 1
                for lim in limits:
                    o = OM.build(L, p, lim)
                    out, steps = OM.open_chase(o)
                    # Open's guards: taken == m (one cycle through R) and spelled length == n (short-cycle retry,
                    # out_tail_tour.rs:26-35); self_close > 0 marks popped whole cycles
                    if steps == o["m"] and len(out) == n:
                        cnt["periodic_not_detected"] += 1
                    else:
                        cnt["periodic_detected"] += 1
                        cnt["periodic_detected_by_len_only"] += int(steps == o["m"])
                        cnt["periodic_self_close"] += int(o["self_close"] > 0)
                    # the generic walk (fallback) reproduces T
                    if bytes(B.plain_inverse(L, p)) != T:
                        cnt["periodic_walk_bad"] += 1
    res = {k: (v if not isinstance(v, (np.integer,)) else int(v)) for k, v in cnt.items()}
    res["secs"] = round(time.time() - t0, 1)
    res["args"] = dict(sigma=sigma, nmax=nmax, L0=L0, limits=limits)
    print(json.dumps(res, default=int))


if __name__ == "__main__":
    main()
