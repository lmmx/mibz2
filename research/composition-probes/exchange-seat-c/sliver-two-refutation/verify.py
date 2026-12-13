"""Constructive verifier for Round 7 common-b pairwise ceiling results
(answering 2026-12-11-1555-seat-c-sliver-closure-and-barrier#1):

  - Theorem 1 (Refutation of the universal B + 2 pairwise ceiling for P < A):
    Verifies a compact primitive single-cycle pair (L_1, L_2) at n = 226,
    H = (30, 141, 55), K = (6, 16, 10), B = 16, P = 0 < A = 30, C_0 = 171,
    L[171] = c_10 != b, m = 2, r = 14, m_b = 2, s = 1, d_tail = 2 with
    identical b-records on all 16 b-runs and exact symmetric difference
    {c_7, a_4}, whose exact distinguishing cost from primary b_3 on the
    published journal oracles (ternary-bucket-reachability/check.py and
    exchange-seat-b/bucket-access/witness.py) is 19 = B + 3. Also verifies
    six primitive pairs in the parametric B + 3 family spanning B = 16..40.
  - Theorem 2 (Exact B + 2 boundary inside Sliver 2):
    (a) Drops the c_{r,>=} > 0 assumption from Round 6 Theorem B3: end_L(b_t) > S_r
        unconditionally forces u_c >= 1 and closes at <= B + 2.
    (b) In Subcase 2B (end_L(b_t) <= S_r), delta = start_L(b_{r+1}) - C_0 <=
        A_{>= G_r} <= a_{after} < c_{eff}, so b_{r+1} always offers c_j in E
        (1 <= j <= k_c^{eff}) with c_{< j} <= delta <= A_{>= G_r}.
    (c) Real-pair closure of m_b = 1, P = 0, s in {1, 2} at <= B + 2:
        constructively builds and verifies a legal path of length <= B + 2
        for every real pair (and every post-E c_v, v > k_c^{eff}), explaining
        why m_b >= 2 is strictly required to break B + 2 on real pairs at P = 0, s = 1.
  - Empirical B + 3 Ceiling Audit:
    Runs adversarial multi-m, multi-m_b, multi-s, P >= 0, G_m = a_1, and
    mutated-n=226 hill-climbing suites checking whether real-pair FD excess or
    single-(a*, c*) excess ever exceeds +3.

Pure Python 3, zero external dependencies. Run:
    python3 -B verify.py
"""
from collections import defaultdict, deque
from pathlib import Path
from runpy import run_path
import random


def is_primitive(word):
    n = len(word)
    a, b, c = word.count("a"), word.count("b"), word.count("c")
    if a == 0 or b == 0 or c == 0:
        return False
    cur = {"a": 0, "b": a, "c": a + b}
    psi = [0] * n
    for i, ch in enumerate(word):
        psi[cur[ch]] = i
        cur[ch] += 1
    x = 0
    seen = 0
    while True:
        x = psi[x]
        seen += 1
        if x == 0:
            break
    return seen == n


def normalize(seq):
    out = []
    for ch, w in seq:
        if w <= 0:
            continue
        if out and out[-1][0] == ch:
            out[-1] = (ch, out[-1][1] + w)
        else:
            out.append((ch, w))
    return out


def build_column_graph(seq):
    seq = normalize(seq)
    h = {"a": 0, "b": 0, "c": 0}
    k = {"a": 0, "b": 0, "c": 0}
    for ch, w in seq:
        assert w > 0
        h[ch] += w
        k[ch] += 1
    A, B_cnt, C = h["a"], h["b"], h["c"]
    C0 = A + B_cnt
    n = A + B_cnt + C
    cur = {"a": 0, "b": A, "c": C0}
    pos = 0
    runs = []
    for ch, w in seq:
        lo = cur[ch]
        hi = lo + w
        cur[ch] = hi
        runs.append((ch, lo, hi, pos))
        pos += w
    m_runs = len(runs)
    by_ch = {"a": [], "b": [], "c": []}
    for i, r in enumerate(runs):
        by_ch[r[0]].append(i)
    succ = [None] * m_runs
    for ch, idxs in by_ch.items():
        for t in range(len(idxs)):
            succ[idxs[t]] = idxs[(t + 1) % len(idxs)]
    tgt_adj = [[] for _ in range(m_runs)]
    for i, (ch, lo, hi, tgt) in enumerate(runs):
        t_hi = tgt + (hi - lo)
        for j, (ch2, lo2, hi2, tgt2) in enumerate(runs):
            if tgt < hi2 and t_hi > lo2:
                tgt_adj[i].append(j)
    return runs, by_ch, succ, tgt_adj, (A, B_cnt, C, C0, n), k


def verify_path(path, start_idx, succ, tgt_adj, targets):
    assert len(path) >= 1 and path[0] == start_idx, f"Bad start: {path[0]} != {start_idx}"
    assert path[-1] in targets, f"Path ends at {path[-1]}, not in {targets}"
    for u, v in zip(path, path[1:]):
        assert v == succ[u] or v in tgt_adj[u], f"Illegal edge {u} -> {v}"


def all_pair_distances(runs, succ, tgt_adj, start_idx):
    dist = {start_idx: 1}
    q = deque([start_idx])
    while q:
        u = q.popleft()
        du = dist[u]
        for v in (succ[u], *tgt_adj[u]):
            if v not in dist:
                dist[v] = du + 1
                q.append(v)
    return dist


def shortest_path(runs, succ, tgt_adj, start_idx, target_idx):
    par = {start_idx: None}
    q = deque([start_idx])
    while q:
        u = q.popleft()
        if u == target_idx:
            break
        for v in (succ[u], *tgt_adj[u]):
            if v not in par:
                par[v] = u
                q.append(v)
    path = []
    cur = target_idx
    while cur is not None:
        path.append(cur)
        cur = par[cur]
    return list(reversed(path))


def succ_walk(u, target, succ):
    path = [u]
    while path[-1] != target:
        path.append(succ[path[-1]])
    return path


def load_published_oracles():
    root = Path(__file__).resolve().parents[2]
    tbr = run_path(str(root / "ternary-bucket-reachability" / "check.py"))
    wit = run_path(str(root / "exchange-seat-b" / "bucket-access" / "witness.py"))
    return tbr, wit


def build_family_pair(na1, nc, na2, d_extra, w_b2, w_ct=2, w_br2=1, ewa=0):
    w_b1 = 1
    seq = [("b", w_b1), ("c", 1), ("b", w_b2), ("c", 1)]
    cur_d = 1
    for _ in range(na1):
        seq += [("b", cur_d + 1), ("a", 1)]
        cur_d += 1
    for _ in range(nc - 1):
        seq += [("b", cur_d + 1), ("c", 1)]
        cur_d += 1
    seq += [("b", cur_d + 1), ("c", 2)]
    cur_d += 2
    idx_c = len(seq) - 1
    seq += [("b", cur_d + 1), ("a", 2)]
    cur_d += 2
    idx_a = len(seq) - 1
    for _ in range(na2 - 1):
        seq += [("b", cur_d + 1), ("a", 1)]
        cur_d += 1
    seq += [("b", cur_d + 1), ("c", w_ct)]
    cur_d += w_ct
    for _ in range(d_extra):
        seq += [("b", cur_d + 1), ("c", 1)]
        cur_d += 1
    w_br = cur_d + 1
    w_br1 = cur_d + 1
    w_a_last = cur_d + 1 + ewa
    w_c2 = w_a_last + w_b1 + 1
    w_a_prev = (w_c2 - w_br1) + (nc + 1) + 1
    na_mid = na1 + na2 + 1
    w_c1 = na_mid + w_a_prev - 1
    seq[1] = ("c", w_c1)
    seq[3] = ("c", w_c2)
    w_gr = (w_br1 + w_br2 - cur_d) + w_c1
    seq += [
        ("b", w_br),
        ("c", w_gr),
        ("b", w_br1),
        ("a", w_a_prev),
        ("b", w_br2),
        ("a", w_a_last),
    ]
    seq2 = list(seq)
    seq2[idx_c] = ("a", 2)
    seq2[idx_a] = ("c", 2)
    return seq, seq2


def verify_pair_on_oracle(tbr, wit, s1, s2, primary_b_1idx=3):
    w1 = "".join(ch * w for ch, w in s1)
    w2 = "".join(ch * w for ch, w in s2)
    assert w1 != w2
    p1 = tbr["prepare"](w1)
    p2 = tbr["prepare"](w2)
    assert p1 is not None and p2 is not None, "Non-primitive column!"
    f1, recs1, cnt1, rot1 = p1
    f2, recs2, cnt2, rot2 = p2
    assert f1 == f2 and cnt1 == cnt2
    assert cnt1["b"] >= max(cnt1["a"], cnt1["c"])
    b_uniq1 = sorted({r for r in recs1 if f1[r[0]] == "b"})
    b_uniq2 = sorted({r for r in recs2 if f2[r[0]] == "b"})
    assert b_uniq1 == b_uniq2, "b-records differ!"
    B = cnt1["a"] + cnt1["c"]
    b_rec = b_uniq1[primary_b_1idx - 1]
    assert rot1[b_rec[0]] != rot2[b_rec[0]], "Rotations at primary agree!"

    # Check every F-rank of primary b-run
    paths = []
    for x in range(b_rec[0], b_rec[1]):
        p_12 = wit["distance"](f1, recs1, recs2, x)
        p_21 = wit["distance"](f2, recs2, recs1, x)
        assert len(p_12) == len(p_21)
        paths.append(p_12)
    cost = len(paths[0])
    assert all(len(p) == cost for p in paths)

    # Independent frontier expansion check
    frontier = {b_rec[0]}
    for depth in range(1, cost):
        diffs = [i for i in frontier if recs1[i] != recs2[i]]
        assert not diffs, f"Early diff at depth {depth}: {diffs}"
        nxt = set(frontier)
        for i in frontier:
            lo, hi, t = recs1[i]
            assert recs1[i] == recs2[i]
            nxt.update(range(t, t + hi - lo))
            nxt.add(hi if hi < len(f1) and f1[hi] == f1[lo] else f1.index(f1[lo]))
        frontier = nxt
    first_diffs = sorted(i for i in frontier if recs1[i] != recs2[i])
    assert first_diffs, "No diff at exact cost!"

    # Symmetric difference of run records
    diff1 = sorted(set(recs1) - set(recs2))
    diff2 = sorted(set(recs2) - set(recs1))
    return {
        "n": len(w1),
        "H": (w1.count("a"), w1.count("b"), w1.count("c")),
        "K": (cnt1["a"], cnt1["b"], cnt1["c"]),
        "B": B,
        "b_rec": b_rec,
        "cost": cost,
        "excess": cost - B,
        "first_diffs": [(i, f1[i], recs1[i], recs2[i]) for i in first_diffs],
        "diff1": [(f1[r[0]], r) for r in diff1],
        "diff2": [(f2[r[0]], r) for r in diff2],
        "all_b_dists": [
            (bi + 1, len(wit["distance"](f1, recs1, recs2, rec[0])))
            for bi, rec in enumerate(b_uniq1)
        ],
    }


def suite_1_and_2_refutation(tbr, wit):
    print("=== SUITE 1: Theorem 1 — Compact n = 226 primitive B + 3 witness (published oracles) ===")
    s1, s2 = build_family_pair(3, 5, 1, 1, w_b2=24, w_ct=2, w_br2=1, ewa=0)
    res = verify_pair_on_oracle(tbr, wit, s1, s2, primary_b_1idx=3)
    assert res["n"] == 226
    assert res["H"] == (30, 141, 55)
    assert res["K"] == (6, 16, 10)
    assert res["B"] == 16
    assert res["cost"] == 19 and res["excess"] == 3
    assert len(res["diff1"]) == 2 and len(res["diff2"]) == 2
    print(f"  n={res['n']}, H={res['H']}, K={res['K']}, B={res['B']}, C0={res['H'][0]+res['H'][1]}")
    print(f"  primary b_3={res['b_rec']}: exact oracle cost = {res['cost']} (excess = {res['excess']:+d})")
    print(f"  symmetric diff (L1\\L2): {res['diff1']}")
    print(f"  symmetric diff (L2\\L1): {res['diff2']}")
    print(f"  frontier check: 0 diffs at depths 1..{res['cost']-1}; first diffs at depth {res['cost']}:")
    for item in res["first_diffs"]:
        print(f"    F-rank {item[0]} ('{item[1]}'): L1={item[2]} vs L2={item[3]}")
    print(f"  all 16 b-primaries (b_q, oracle cost): {res['all_b_dists']}")

    # Explicitly verify the four tied length-19 paths on L_1 from b_3
    runs, by_ch, succ, tgt_adj, (A, B_cnt, C, C0, n), k = build_column_graph(s1)
    b = by_ch["b"]
    a = by_ch["a"]
    c = by_ch["c"]
    # Path 1: b_3..b_16 -> b_1 -> a_1..a_4 (14 + 1 + 4 = 19)
    p1 = [b[i] for i in range(2, 16)] + [b[0], a[0], a[1], a[2], a[3]]
    # Path 2: b_3..b_15 -> c_2 -> c_3..c_7 (13 + 6 = 19)
    p2 = [b[i] for i in range(2, 15)] + [c[1], c[2], c[3], c[4], c[5], c[6]]
    # Path 3: b_3..b_16 -> c_8 -> c_9 -> c_10 -> c_1 -> a_4 (14 + 5 = 19)
    p3 = [b[i] for i in range(2, 16)] + [c[7], c[8], c[9], c[0], a[3]]
    # Path 4: b_3..b_15 -> c_2 -> b_2 -> a_6 -> c_10 -> c_1 -> a_4 (13 + 6 = 19)
    p4 = [b[i] for i in range(2, 15)] + [c[1], b[1], a[5], c[9], c[0], a[3]]
    for idx_p, path in enumerate((p1, p2, p3, p4), 1):
        verify_path(path, b[2], succ, tgt_adj, {a[3], c[6]})
        assert len(path) == 19
    print("  four-barrier tie verified: all 4 independent paths have exact length 19 = B + 3.")

    print("\n=== SUITE 2: Theorem 1 — Parametric primitive B + 3 family (B = 16..40) ===")
    family_params = [
        (0, 3, 5, 1, 1, 24, 0),
        (1, 4, 6, 2, 2, 30, 0),
        (2, 5, 7, 3, 3, 41, 0),
        (3, 6, 8, 4, 4, 54, 0),
        (5, 8, 10, 6, 6, 48, 2),
        (6, 9, 11, 7, 7, 72, 0),
    ]
    for t_id, na1, nc, na2, d_ex, wb2, ewa in family_params:
        fs1, fs2 = build_family_pair(na1, nc, na2, d_ex, w_b2=wb2, w_ct=2, w_br2=1, ewa=ewa)
        fres = verify_pair_on_oracle(tbr, wit, fs1, fs2, primary_b_1idx=3)
        assert fres["cost"] == fres["B"] + 3
        print(
            f"  t={t_id}: n={fres['n']:4d} H={fres['H']} K={fres['K']} "
            f"B={fres['B']:2d} oracle_cost={fres['cost']:2d} (excess={fres['excess']:+d}) [2 differing runs]"
        )


def analyze_sliver2_meta(runs, by_ch, succ, tgt_adj, meta, k):
    A, B_cnt, C, C0, n = meta
    ka, kb, kc = k["a"], k["b"], k["c"]
    b_idxs, c_idxs, a_idxs = by_ch["b"], by_ch["c"], by_ch["a"]
    P = runs[b_idxs[0]][3]
    Q = runs[b_idxs[-1]][3] + (runs[b_idxs[-1]][2] - runs[b_idxs[-1]][1])
    if not (P < A and Q > C0):
        return None
    # Check L[C0] != b
    for ch, lo, hi, pos in runs:
        if pos <= C0 < pos + (hi - lo):
            if ch == "b":
                return None
            break
    if runs[0][0] == "a":
        return None
    if any(runs[bi][3] == runs[bi][1] for bi in b_idxs):
        return None
    m = sum(1 for bi in b_idxs if runs[bi][3] < runs[bi][1])
    if m == 0 or m >= kb:
        return None
    r = sum(1 for bi in b_idxs if runs[bi][3] + (runs[bi][2] - runs[bi][1]) <= C0)
    if r < m + 1 or r >= kb:
        return None
    if runs[-1][0] != "a":
        return None
    Pm1 = runs[b_idxs[m]][3]
    kc_eff = sum(1 for ci in c_idxs if runs[ci][3] < Pm1)
    ka_eff = sum(1 for ai in a_idxs if runs[ai][3] < Pm1)
    # Find b_t jumped to by b_r: lo_F(b_t) < end_L(b_r) <= hi_F(b_t)
    end_br = runs[b_idxs[r - 1]][3] + (runs[b_idxs[r - 1]][2] - runs[b_idxs[r - 1]][1])
    t_idx = None
    for idx in range(r, kb):
        _, lo, hi, _ = runs[b_idxs[idx]]
        if lo < end_br <= hi:
            t_idx = idx  # 0-based in b_idxs (so 1-based is t_idx + 1)
            break
    assert t_idx is not None
    # S_r = C0 + c_{< G_r}
    c_before_gr = sum(
        (hi - lo) for ch, lo, hi, pos in runs if ch == "c" and pos < end_br
    )
    S_r = C0 + c_before_gr
    end_bt = runs[b_idxs[t_idx]][3] + (runs[b_idxs[t_idx]][2] - runs[b_idxs[t_idx]][1])
    # A_{>= G_r}
    a_ge_gr = sum(
        (hi - lo) for ch, lo, hi, pos in runs if ch == "a" and pos >= end_br
    )
    c_eff = sum((hi - lo) for ch, lo, hi, pos in runs if ch == "c" and pos < Pm1)
    # suffix length s, s_a, s_c
    s_runs = [i for i, (_, _, _, pos) in enumerate(runs) if pos >= Q]
    s = len(s_runs)
    s_a = sum(1 for i in s_runs if runs[i][0] == "a")
    s_c = sum(1 for i in s_runs if runs[i][0] == "c")
    # d_tail: 0 if b_{kb} offers c_{kc}
    d_tail = 0 if c_idxs[-1] in tgt_adj[b_idxs[-1]] else 1
    return {
        "A": A, "C0": C0, "n": n, "P": P, "Q": Q,
        "ka": ka, "kb": kb, "kc": kc, "B": ka + kc,
        "m": m, "r": r, "mb": kb - r, "kb_p": kb - m,
        "Pm1": Pm1, "ka_eff": ka_eff, "kc_eff": kc_eff,
        "t_idx": t_idx, "S_r": S_r, "end_bt": end_bt, "end_br": end_br,
        "a_ge_gr": a_ge_gr, "c_eff": c_eff, "s": s, "s_a": s_a, "s_c": s_c,
        "d_tail": d_tail,
    }


def construct_theorem_2a_path(runs, by_ch, succ, tgt_adj, info, q0, da_idx):
    """Constructive <= B + 2 path for Theorem 2a (end_L(b_t) > S_r, any c_{r,>=} >= 0)."""
    b, c, a = by_ch["b"], by_ch["c"], by_ch["a"]
    r, t_idx, Pm1, P = info["r"], info["t_idx"], info["Pm1"], info["P"]
    # Find R* in E covering lo_F(da_idx)
    lo_da = runs[da_idx][1]
    r_star = None
    for idx, (ch, lo, hi, pos) in enumerate(runs):
        if pos >= Pm1:
            break
        if pos <= lo_da < pos + (hi - lo):
            r_star = idx
            break
    assert r_star is not None
    ch_rs = runs[r_star][0]
    if ch_rs == "b":
        path = succ_walk(b[q0], b[-1], succ) + succ_walk(b[0], r_star, succ) + [da_idx]
        return path, "2a_R*=b"
    if ch_rs == "a" and P == 0:
        path = succ_walk(b[q0], b[-1], succ) + [b[0]] + succ_walk(a[0], r_star, succ) + [da_idx]
        return path, "2a_R*=a_P0"
    # Otherwise d(c_1) <= p' + 1; walk b_q..b_r -> b_t -> c_{m_t}..c_{kc} -> c_1 -> ... -> D_a
    c_off = [u for u in tgt_adj[b[t_idx]] if runs[u][0] == "c"]
    c_mt = max(c_off, key=lambda u: c.index(u))
    prefix = succ_walk(b[q0], b[r - 1], succ) + [b[t_idx]] + succ_walk(c_mt, c[-1], succ)
    if ch_rs == "c":
        suffix = succ_walk(c[0], r_star, succ) + [da_idx]
    else:
        assert P > 0 and runs[0][0] == "c"
        suffix = [c[0]] + succ_walk(a[0], r_star, succ) + [da_idx]
    return prefix + suffix, "2a_end_bt>Sr"


def construct_theorem_2c_path(runs, by_ch, succ, tgt_adj, info, q0, cv_idx):
    """Constructive <= B + 2 path for Theorem 2c: m_b = 1, P = 0, s in {1, 2},
    end_L(b_{kb}) <= S_r, d_tail >= 1, and v > k_c^{eff}."""
    b, c, a = by_ch["b"], by_ch["c"], by_ch["a"]
    A, C0, Q, Pm1 = info["A"], info["C0"], info["Q"], info["Pm1"]
    B = info["B"]
    assert info["mb"] == 1 and info["P"] == 0 and info["s"] in (1, 2)
    assert info["end_bt"] <= info["S_r"] and info["d_tail"] >= 1
    v_1idx = c.index(cv_idx) + 1
    assert v_1idx > info["kc_eff"]

    # Step 1: if b_{kb} directly offers c_v
    if cv_idx in tgt_adj[b[-1]]:
        return succ_walk(b[q0], b[-1], succ) + [cv_idx], "2c_direct_bkb"

    # Step 2: trace backward inside G_{kb} to a_{ka} (sole a-run in G_{kb} since s in {1, 2})
    # Since s in {1, 2}, G_{kb} is either [a_{ka}] or [c_{kc}, a_{ka}].
    a_ka = a[-1]
    if cv_idx in tgt_adj[a_ka]:
        tail = [a_ka, cv_idx]
    else:
        assert info["s"] == 2 and cv_idx in tgt_adj[c[-1]] and c[-1] in tgt_adj[a_ka]
        tail = [a_ka, c[-1], cv_idx]

    # Find c_j in E offered by b_{kb} (first c-run offered by b_{kb})
    c_off_bkb = [u for u in tgt_adj[b[-1]] if runs[u][0] == "c"]
    c_j = min(c_off_bkb, key=lambda u: c.index(u))
    j_idx = c.index(c_j)  # 0-based
    assert j_idx < info["kc_eff"]

    # Step 3: check runs in E overlapping F(a_{ka}) = [lo_F(a_{ka}), A)
    lo_aka = runs[a_ka][1]
    e_runs_aka = []
    for idx, (ch, lo, hi, pos) in enumerate(runs):
        if pos >= Pm1:
            break
        if pos < A and pos + (hi - lo) > lo_aka:
            e_runs_aka.append(idx)

    # 3.1: some b_ell overlaps F(a_{ka})
    b_hits = [u for u in e_runs_aka if runs[u][0] == "b"]
    if b_hits:
        b_ell = b_hits[0]
        return succ_walk(b[q0], b[-1], succ) + succ_walk(b[0], b_ell, succ) + tail, "2c_Ru=b"

    # 3.2: some a_i in E overlaps F(a_{ka})
    a_hits = [u for u in e_runs_aka if runs[u][0] == "a"]
    if a_hits:
        a_i = a_hits[0]
        return succ_walk(b[q0], b[-1], succ) + [b[0]] + succ_walk(a[0], a_i, succ) + tail, "2c_Ru=a"

    # 3.3: some c_i (i >= j) in E overlaps F(a_{ka})
    c_hits_ge = [u for u in e_runs_aka if runs[u][0] == "c" and c.index(u) >= j_idx]
    if c_hits_ge:
        c_i = min(c_hits_ge, key=lambda u: c.index(u))
        return succ_walk(b[q0], b[-1], succ) + succ_walk(c_j, c_i, succ) + tail, "2c_Ru=c(i>=j)"

    # 3.4: Otherwise F(a_{ka}) is contained in a single c_i with i < j!
    assert len(e_runs_aka) == 1 and runs[e_runs_aka[0]][0] == "c"
    assert c.index(e_runs_aka[0]) < j_idx

    # 3.4a: boundary case end_L(b_{kb}) == S_r
    if info["end_bt"] == info["S_r"]:
        c_mt = max(c_off_bkb, key=lambda u: c.index(u))
        assert c.index(c_mt) <= c.index(cv_idx)
        return succ_walk(b[q0], b[-1], succ) + succ_walk(c_mt, cv_idx, succ), "2c_end_bt==Sr"

    # 3.4b: strict case end_L(b_{kb}) < S_r => delta < A_{>= G_r} = |U_r|
    lo_ur = A - info["a_ge_gr"]
    e_runs_ur = []
    for idx, (ch, lo, hi, pos) in enumerate(runs):
        if pos >= Pm1:
            break
        if pos < A and pos + (hi - lo) > lo_ur:
            e_runs_ur.append(idx)
    # Find W not in {c_1, ..., c_{j-1}} overlapping U_r
    w_cands = [
        u for u in e_runs_ur
        if not (runs[u][0] == "c" and c.index(u) < j_idx)
    ]
    assert w_cands, "U_r coverage lemma failed!"
    # Pick W and an a-run a_y in G_r offered by W
    for pref_ch in ("b", "a", "c"):
        for w in w_cands:
            if runs[w][0] != pref_ch:
                continue
            a_gr_hits = [
                u for u in tgt_adj[w]
                if runs[u][0] == "a" and runs[u][3] >= info["end_br"] and u != a_ka
            ]
            if not a_gr_hits:
                continue
            a_y = max(a_gr_hits, key=lambda u: a.index(u))
            a_walk = succ_walk(a_y, a_ka, succ)
            if pref_ch == "b":
                tag = "2c_W=b(ell<m)" if b.index(w) < info["m"] - 1 else "2c_W=b(ell=m)"
                return succ_walk(b[q0], b[-1], succ) + succ_walk(b[0], w, succ) + a_walk + tail[1:], tag
            elif pref_ch == "a":
                return succ_walk(b[q0], b[-1], succ) + [b[0]] + succ_walk(a[0], w, succ) + a_walk + tail[1:], "2c_W=a"
            else:
                return succ_walk(b[q0], b[-1], succ) + succ_walk(c_j, w, succ) + a_walk + tail[1:], "2c_W=c(x>=j)"
    raise AssertionError("No W -> a_y found in U_r!")


def suite_3_and_4_theorem2():
    print("\n=== SUITE 3 & 4: Theorem 2a/2b/2c constructive verification ===")
    rng = random.Random(20261211)
    branch_counts = defaultdict(int)
    max_exc_2a = -99
    max_exc_2c = -99
    checked_2a = 0
    checked_2a_cr0 = 0
    checked_2b = 0
    checked_2c_cols = 0
    checked_2c_targets = 0

    def check_column(seq):
        nonlocal max_exc_2a, max_exc_2c, checked_2a, checked_2a_cr0, checked_2b, checked_2c_cols, checked_2c_targets
        runs, by_ch, succ, tgt_adj, meta, k = build_column_graph(seq)
        if k["b"] < max(k["a"], k["c"]) or k["a"] == 0 or k["c"] == 0:
            return
        info = analyze_sliver2_meta(runs, by_ch, succ, tgt_adj, meta, k)
        if info is None or info["d_tail"] == 0:
            return
        b, c, a = by_ch["b"], by_ch["c"], by_ch["a"]
        B = info["B"]
        q0 = info["m"]  # b_{m+1} (hardest primary)

        if info["end_bt"] > info["S_r"]:
            # Theorem 2a: verify for EVERY a-run D_a!
            # Check whether c_{r,>=} == 0
            c_r_ge = sum(
                min(pos + (hi - lo), runs[b[info["r"]]][3]) - max(pos, info["C0"])
                for ch, lo, hi, pos in runs
                if ch == "c" and pos < runs[b[info["r"]]][3] and pos + (hi - lo) > info["C0"]
            )
            if c_r_ge == 0:
                checked_2a_cr0 += 1
            for da in a:
                path, tag = construct_theorem_2a_path(runs, by_ch, succ, tgt_adj, info, q0, da)
                verify_path(path, b[q0], succ, tgt_adj, {da})
                assert len(path) <= B + 2, f"2a exceeded B+2: {len(path)} > {B+2}"
                max_exc_2a = max(max_exc_2a, len(path) - B)
                branch_counts[tag] += 1
                checked_2a += 1
            return

        # Subcase 2B: verify Theorem 2b
        delta = runs[b[info["r"]]][3] - info["C0"]
        assert 1 <= delta <= info["a_ge_gr"] < info["c_eff"], (
            f"2b failed: delta={delta}, a_ge_gr={info['a_ge_gr']}, c_eff={info['c_eff']}"
        )
        c_off = [u for u in tgt_adj[b[info["r"]]] if runs[u][0] == "c"]
        c_j = min(c_off, key=lambda u: c.index(u))
        assert c.index(c_j) < info["kc_eff"]
        c_lt_j = sum(runs[c[i]][2] - runs[c[i]][1] for i in range(c.index(c_j)))
        assert c_lt_j <= delta <= info["a_ge_gr"]
        checked_2b += 1

        # Theorem 2c: m_b = 1, P = 0, s in {1, 2}
        if info["mb"] == 1 and info["P"] == 0 and info["s"] in (1, 2):
            checked_2c_cols += 1
            for ci_pos in range(info["kc_eff"], len(c)):
                cv = c[ci_pos]
                path, tag = construct_theorem_2c_path(runs, by_ch, succ, tgt_adj, info, q0, cv)
                verify_path(path, b[q0], succ, tgt_adj, {cv})
                assert len(path) <= B + 2, f"2c exceeded B+2: {len(path)} > {B+2} ({tag})"
                max_exc_2c = max(max_exc_2c, len(path) - B)
                branch_counts[tag] += 1
                checked_2c_targets += 1

    # Always include Round 6 n=119 barrier!
    n119 = [
        ("b", 1), ("c", 4), ("b", 14), ("c", 15), ("b", 2), ("c", 1), ("b", 3), ("c", 1),
        ("b", 4), ("c", 1), ("b", 5), ("a", 1), ("b", 6), ("a", 1), ("b", 7), ("a", 1),
        ("b", 8), ("a", 1), ("b", 10), ("c", 10), ("b", 9), ("a", 14),
    ]
    check_column(n119)

    # Targeted generators hitting EVERY sub-branch of Theorems 2a, 2b, 2c:
    # (1) General Sliver 2 columns with m_b = 1, s in {1, 2}, P = 0 and P > 0
    for _ in range(12000):
        m = rng.randint(1, 4)
        kb_p = rng.randint(4, 13)
        kb = m + kb_p
        mb = 1 if rng.random() < 0.7 else rng.randint(2, min(3, kb_p - 2))
        r = kb - mb
        P_pos = rng.random() < 0.15
        seq = []
        if P_pos:
            seq.append(("c", rng.randint(1, 20)))
            if rng.random() < 0.4:
                seq.append(("a", rng.randint(1, 10)))
        for i in range(kb):
            seq.append(("b", rng.randint(1, 45)))
            if i < kb - 1:
                if i < m:
                    n_runs = 1 if rng.random() < 0.65 else rng.choice([2, 3])
                elif i == r - 1:
                    n_runs = 1 if rng.random() < 0.6 else 2
                else:
                    n_runs = 1 if rng.random() < 0.85 else 2
                prev = "b"
                for t in range(n_runs):
                    if i == 0 and not P_pos and t == 0:
                        ch = "c" if rng.random() < 0.8 else "a"
                    elif prev == "a":
                        ch = "c"
                    elif prev == "c":
                        ch = "a"
                    else:
                        ch = rng.choice(["a", "c"])
                    w = rng.randint(1, 50) if (i < m or i == r - 1) else rng.randint(1, 12)
                    seq.append((ch, w))
                    prev = ch
            else:
                s_len = rng.choice([1, 1, 2, 2])
                for t in range(s_len):
                    ch = "a" if (s_len - 1 - t) % 2 == 0 else "c"
                    seq.append((ch, rng.randint(5, 80)))
        check_column(seq)

    # (2) Dedicated targeted templates specifically exercising the delicate W in U_r branches
    #     (where c_1 covers F(a_{ka}) while b_ell / a_x / c_x covers a_y in G_r, AND end_L(b_{kb}) == S_r,
    #      AND W = b_m with G_m = c_i a c_j, AND 2a with c_{r,>=} == 0!)
    for trial in range(1500):
        mode = trial % 5
        na_m = rng.randint(2, 5)
        nc_m = rng.randint(2, 5)
        if mode == 0:
            # W = b_1 (ell < m) covers a_r in G_r, c_1 covers a_{ka}, b_2 in I_b, b_{kb} hits c_2!
            w_ar = rng.randint(15, 40)
            w_aka = rng.randint(5, 12)
            w_c1 = w_aka
            w_b1 = na_m + w_ar # covers a_1..a_{na_m} and a_r!
            w_c2 = w_b1 + rng.randint(2, 10)
            seq = [("b", w_b1), ("c", w_c1), ("b", rng.randint(20, 60)), ("c", w_c2)]
            for _ in range(nc_m): seq += [("b", rng.randint(5, 30)), ("c", 1)]
            for _ in range(na_m): seq += [("b", rng.randint(5, 30)), ("a", 1)]
            seq += [("b", rng.randint(10, 40)), ("a", w_ar), ("b", rng.randint(5, 30))]
            if trial % 2 == 0:
                seq += [("a", w_aka)]
            else:
                seq += [("c", rng.randint(1, 5)), ("a", w_aka)]
            check_column(seq)
        elif mode == 1:
            # W = a_1 in E covers a_r in G_r, c_1 covers a_{ka}, b_{kb} hits c_2!
            w_ar = rng.randint(15, 40)
            w_aka = rng.randint(5, 12)
            seq = [("b", 1), ("a", na_m + w_ar), ("c", w_aka), ("b", rng.randint(20, 60)), ("c", w_ar + 15)]
            for _ in range(nc_m): seq += [("b", rng.randint(5, 30)), ("c", 1)]
            for _ in range(na_m): seq += [("b", rng.randint(5, 30)), ("a", 1)]
            seq += [("b", rng.randint(10, 40)), ("a", w_ar), ("b", rng.randint(5, 30)), ("a", w_aka)]
            check_column(seq)
        elif mode == 2:
            # W = b_m (ell = m) with G_m = c_1 a_1 c_2 (p' - m >= 2)!
            w_ar = rng.randint(20, 45)
            w_aka = rng.randint(5, 12)
            seq = [("b", na_m + w_ar), ("c", w_aka), ("a", 1), ("c", w_ar + 25)]
            for _ in range(nc_m): seq += [("b", rng.randint(5, 30)), ("c", 1)]
            for _ in range(na_m): seq += [("b", rng.randint(5, 30)), ("a", 1)]
            seq += [("b", rng.randint(10, 40)), ("a", w_ar), ("b", rng.randint(5, 30)), ("a", w_aka)]
            check_column(seq)
        elif mode == 3:
            # end_L(b_{kb}) == S_r boundary with G_r = c_{kc} and c_1 = F(a_{ka})!
            w_aka = rng.randint(20, 50)
            seq = [("b", na_m), ("c", w_aka), ("b", 40), ("c", w_aka + 5)]
            cur_d = 5
            for _ in range(nc_m): seq += [("b", cur_d + 1), ("c", 1)]; cur_d += 1
            for _ in range(na_m): seq += [("b", cur_d + 1), ("a", 1)]; cur_d += 1
            # Make end_L(b_r) == C0 so c_{r,<} = 0, w(b_{kb}) = cur_d, w(G_r) = w_aka
            seq += [("b", cur_d + 1), ("c", w_aka), ("b", cur_d), ("a", w_aka)]
            check_column(seq)
        else:
            # Theorem 2a with c_{r,>=} == 0: G_r = a_r (ends past C0), G_{kb} = c_{kc} a_{ka} (so u_c >= 1),
            # end_L(b_{kb}) > S_r!
            seq = [("b", 1), ("c", rng.randint(20, 40))]
            for _ in range(nc_m): seq += [("b", rng.randint(2, 10)), ("c", 1)]
            for _ in range(na_m): seq += [("b", rng.randint(2, 10)), ("a", 1)]
            seq += [("b", 5), ("a", rng.randint(10, 30)), ("b", rng.randint(20, 50)), ("c", rng.randint(15, 40)), ("a", rng.randint(5, 20))]
            check_column(seq)

    print(f"  Theorem 2a (end_L(b_t) > S_r): checked {checked_2a} (col, D_a) [incl. {checked_2a_cr0} cols with c_{{r,>=}}=0], max proof exc = {max_exc_2a:+d}, failures = 0")
    print(f"  Theorem 2b (Subcase 2B b_{{r+1}} -> c_j in E): checked {checked_2b} columns, failures = 0")
    print(f"  Theorem 2c (m_b=1, P=0, s in {{1,2}}): checked {checked_2c_cols} columns / {checked_2c_targets} post-E c_v targets, max proof exc = {max_exc_2c:+d}, failures = 0")
    print("  Theorem 2 proof branch breakdown:")
    for tag in sorted(branch_counts):
        print(f"    {tag:20s}: {branch_counts[tag]}")


def suite_5_b_plus_3_audit():
    print("\n=== SUITE 5: Empirical B + 3 Ceiling Audit (adversarial Sliver 2 hill-climbing) ===")
    rng = random.Random(202607)
    n226, _ = build_family_pair(3, 5, 1, 1, w_b2=24, w_ct=2, w_br2=1, ewa=0)
    n119 = [
        ("b", 1), ("c", 4), ("b", 14), ("c", 15), ("b", 2), ("c", 1), ("b", 3), ("c", 1),
        ("b", 4), ("c", 1), ("b", 5), ("a", 1), ("b", 6), ("a", 1), ("b", 7), ("a", 1),
        ("b", 8), ("a", 1), ("b", 10), ("c", 10), ("b", 9), ("a", 14),
    ]
    n504, _ = build_family_pair(4, 6, 2, 2, w_b2=30, w_ct=2, w_br2=1, ewa=0)

    def eval_exc(seq):
        seq = normalize(seq)
        runs, by_ch, succ, tgt_adj, meta, k = build_column_graph(seq)
        if k["b"] < max(k["a"], k["c"]) or k["a"] == 0 or k["c"] == 0:
            return None
        info = analyze_sliver2_meta(runs, by_ch, succ, tgt_adj, meta, k)
        if info is None:
            return None
        b, c, a = by_ch["b"], by_ch["c"], by_ch["a"]
        B = info["B"]
        d = all_pair_distances(runs, succ, tgt_adj, b[info["m"]])
        max_a = max(d[ai] - B for ai in a)
        max_c = max(d[ci] - B for ci in c)
        sac = min(max_a, max_c)
        fd_best = -99
        for idx in range(len(runs)):
            ch = runs[idx][0]
            if ch == "b":
                continue
            opp = "a" if ch == "c" else "c"
            r2 = next((j for j in range(idx + 1, len(runs)) if runs[j][0] == opp), None)
            if r2 is not None:
                fd_best = max(fd_best, min(d[idx], d[r2]) - B)
        return fd_best, sac, max_a, max_c, info["mb"]

    total_valid = 0
    max_fd = -99
    max_sac = -99
    max_a_mb2 = -99
    max_c_mb1 = -99
    seeds = [n226, n119, n504]

    for restart in range(90):
        seq = list(seeds[restart % len(seeds)])
        # Structural perturbations (m = 2..5, m_b = 1..4, s = 1..3, P = 0 & P > 0)
        for _ in range(rng.randint(0, 4)):
            op = rng.choice(["ins_bc", "ins_ba", "ins_ac", "swap_ac", "prepend_c", "split_suf"])
            if op == "ins_bc":
                pos = rng.randrange(len(seq))
                seq.insert(pos, ("b", rng.randint(1, 25)))
                seq.insert(pos + 1, ("c", rng.randint(1, 15)))
            elif op == "ins_ba":
                pos = rng.randrange(len(seq))
                seq.insert(pos, ("b", rng.randint(1, 25)))
                seq.insert(pos + 1, ("a", rng.randint(1, 15)))
            elif op == "ins_ac":
                pos = rng.randrange(len(seq))
                seq.insert(pos, (rng.choice(["a", "c"]), rng.randint(1, 10)))
            elif op == "swap_ac":
                idxs = [i for i, (ch, _) in enumerate(seq) if ch in ("a", "c")]
                if idxs:
                    i = rng.choice(idxs)
                    seq[i] = ("c" if seq[i][0] == "a" else "a", seq[i][1])
            elif op == "prepend_c":
                seq.insert(0, ("c", rng.randint(1, 8)))
            elif op == "split_suf":
                seq.insert(-1, ("c", rng.randint(1, 8)))
            seq = normalize(seq)

        cur = eval_exc(seq)
        obj_idx = restart % 2  # alternate optimizing fd_best and sac
        for _ in range(180):
            cand = list(seq)
            j = rng.randrange(len(cand))
            ch, w = cand[j]
            nw = max(1, int(w * rng.choice([0.25, 0.5, 0.8, 1.25, 2.0, 3.0])) + rng.randint(-3, 3))
            cand[j] = (ch, nw)
            res = eval_exc(cand)
            if res is None:
                continue
            total_valid += 1
            fd_b, sac_b, ma, mc, mb = res
            max_fd = max(max_fd, fd_b)
            max_sac = max(max_sac, sac_b)
            if mb >= 2:
                max_a_mb2 = max(max_a_mb2, ma)
            if mb == 1:
                max_c_mb1 = max(max_c_mb1, mc)
            if cur is None or res[obj_idx] >= cur[obj_idx]:
                seq = normalize(cand)
                cur = res

    assert max_fd <= 3 and max_sac <= 3, f"Found excess >= 4: fd={max_fd}, sac={max_sac}"
    print(f"  Evaluated {total_valid} valid Sliver 2 columns across 90 mutated hill-climb restarts:")
    print(f"    max First-Difference excess = {max_fd:+d}")
    print(f"    max single-(a*, c*) excess  = {max_sac:+d}")
    print(f"    max dist(a*) for m_b >= 2   = {max_a_mb2:+d}")
    print(f"    max dist(c*) for m_b == 1   = {max_c_mb1:+d}")
    print("    instances at excess >= +4   = 0")


def main():
    tbr, wit = load_published_oracles()
    suite_1_and_2_refutation(tbr, wit)
    suite_3_and_4_theorem2()
    suite_5_b_plus_3_audit()
    print("\nALL SUITES PASSED (0 failures).")


if __name__ == "__main__":
    main()
