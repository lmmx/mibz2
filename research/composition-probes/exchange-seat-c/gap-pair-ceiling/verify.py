"""Verify the universal B+2 pairwise ceiling for common most-expensive middle
bucket b with P >= A when C_0 falls in a b-free gap (2026-12-11-0336-seat-b-pair-ceiling#1).

Pure Python 3, zero external dependencies. Run:
    python3 -B verify.py
"""
from collections import defaultdict, deque
import random


def is_primitive(word):
    """Exact single-cycle check for the LF / psi permutation of a ternary column."""
    n = len(word)
    a = word.count("a")
    b = word.count("b")
    c = word.count("c")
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


def word_to_rle(word):
    seq = []
    n = len(word)
    i = 0
    while i < n:
        j = i + 1
        while j < n and word[j] == word[i]:
            j += 1
        seq.append((word[i], j - i))
        i = j
    return seq


def build_graph(s1, s2):
    """Build exact offer graph on run-length encoded columns s1, s2 = [(ch, w), ...]."""
    h1 = {"a": 0, "b": 0, "c": 0}
    k1 = {"a": 0, "b": 0, "c": 0}
    for ch, w in s1:
        assert w > 0
        h1[ch] += w
        k1[ch] += 1
    h2 = {"a": 0, "b": 0, "c": 0}
    k2 = {"a": 0, "b": 0, "c": 0}
    for ch, w in s2:
        assert w > 0
        h2[ch] += w
        k2[ch] += 1
    assert h1 == h2 and k1 == k2
    A, B, C = h1["a"], h1["b"], h1["c"]
    C0 = A + B
    n = A + B + C

    def to_runs(seq):
        cur = {"a": 0, "b": A, "c": C0}
        pos = 0
        runs = []
        for ch, w in seq:
            lo = cur[ch]
            hi = lo + w
            cur[ch] = hi
            runs.append((ch, lo, hi, pos))
            pos += w
        return runs

    r1, r2 = to_runs(s1), to_runs(s2)
    b1 = [r for r in r1 if r[0] == "b"]
    b2 = [r for r in r2 if r[0] == "b"]
    assert b1 == b2
    set2 = set(r2)
    m = len(r1)
    by_ch = {"a": [], "b": [], "c": []}
    for idx, r in enumerate(r1):
        by_ch[r[0]].append(idx)
    succ = [None] * m
    for ch, idxs in by_ch.items():
        for t in range(len(idxs)):
            succ[idxs[t]] = idxs[(t + 1) % len(idxs)]
    tgt_adj = [[] for _ in range(m)]
    for i, (ch, lo, hi, tgt) in enumerate(r1):
        t_hi = tgt + (hi - lo)
        for j, (ch2, lo2, hi2, tgt2) in enumerate(r1):
            if tgt < hi2 and t_hi > lo2:
                tgt_adj[i].append(j)
    diff = [r not in set2 for r in r1]
    assert any(diff)
    return r1, r2, by_ch, succ, tgt_adj, diff, (A, B, C, C0, n), k1


def exact_distances(r1, by_ch, succ, tgt_adj, diff):
    """Exact minimum distinguishing depth from every run in r1."""
    m = len(r1)
    rev = [[] for _ in range(m)]
    for u in range(m):
        rev[succ[u]].append(u)
        for v in tgt_adj[u]:
            rev[v].append(u)
    dist = [10**9] * m
    q = deque()
    for i in range(m):
        if diff[i]:
            dist[i] = 1
            q.append(i)
    while q:
        v = q.popleft()
        dv = dist[v] + 1
        for u in rev[v]:
            if dist[u] > dv:
                dist[u] = dv
                q.append(u)
    return dist


def verify_path(path, start_idx, succ, tgt_adj, diff):
    assert len(path) >= 1 and path[0] == start_idx
    assert diff[path[-1]], f"Path does not end at a differing run: {path}"
    for u, v in zip(path, path[1:]):
        assert v == succ[u] or v in tgt_adj[u], f"Illegal offer edge {u} -> {v}"


def constructive_proof_path(s1, s2, q_pos):
    """Construct an explicit legal offer-graph path from b-run #q_pos (0-indexed)
    to a differing run of length <= B + 2, implementing the universal proof."""
    r1, r2, by_ch, succ, tgt_adj, diff, (A, B, C, C0, n), k1 = build_graph(s1, s2)
    kb, ka, kc = k1["b"], k1["a"], k1["c"]
    b_idxs = by_ch["b"]
    c_idxs = by_ch["c"]
    a_idxs = by_ch["a"]
    p = b_idxs[0]
    c1 = c_idxs[0]
    a1 = a_idxs[0]
    ckc = c_idxs[-1]
    aka = a_idxs[-1]
    bq = b_idxs[q_pos]
    assert r1[b_idxs[0]][3] > A, "Requires P > A"
    assert r1[0][0] == "c" and r1[-1][0] != "c"

    def truncate_at_diff(path):
        for i, u in enumerate(path):
            if diff[u]:
                return path[: i + 1]
        return None

    def walk_c_to_diff(start_c):
        cur = start_c
        res = [cur]
        while not diff[cur]:
            cur = succ[cur]
            res.append(cur)
        return res

    def half_prefix_walk_from_c1():
        da = next(i for i in a_idxs if diff[i])
        lo_da, hi_da = r1[da][1], r1[da][2]
        for s in range(p):
            tgt = r1[s][3]
            t_hi = tgt + (r1[s][2] - r1[s][1])
            if tgt < hi_da and t_hi > lo_da:
                if r1[s][0] == "c":
                    path = [c1]
                    cur = c1
                    while cur != s:
                        cur = succ[cur]
                        path.append(cur)
                    path.append(da)
                    return truncate_at_diff(path)
                path = [c1, a1]
                cur = a1
                while cur != s:
                    cur = succ[cur]
                    path.append(cur)
                path.append(da)
                return truncate_at_diff(path)
        raise AssertionError("No prefix run covers da")

    def half_prefix_walk_from_aka():
        da = next(i for i in a_idxs if diff[i])
        lo_da, hi_da = r1[da][1], r1[da][2]
        for s in range(p):
            tgt = r1[s][3]
            t_hi = tgt + (r1[s][2] - r1[s][1])
            if tgt < hi_da and t_hi > lo_da:
                if r1[s][0] == "a":
                    path = [aka, a1]
                    cur = a1
                    while cur != s:
                        cur = succ[cur]
                        path.append(cur)
                    path.append(da)
                    return truncate_at_diff(path), "a"
                path = [aka, ckc, c1]
                cur = c1
                while cur != s:
                    cur = succ[cur]
                    path.append(cur)
                path.append(da)
                return truncate_at_diff(path), "c"
        raise AssertionError("No prefix run covers da")

    # Number of b-runs strictly before C0
    r = sum(1 for bi in b_idxs if r1[bi][3] + (r1[bi][2] - r1[bi][1]) <= C0)
    assert any(r1[bi][3] + (r1[bi][2] - r1[bi][1]) > C0 for bi in b_idxs)

    # Seat B's case L[C0] == 'b' (included for completeness)
    if any(r1[bi][3] <= C0 < r1[bi][3] + (r1[bi][2] - r1[bi][1]) for bi in b_idxs):
        path = [bq]
        cur = bq
        while c1 not in tgt_adj[cur]:
            cur = succ[cur]
            path.append(cur)
        path.extend(half_prefix_walk_from_c1())
        res = truncate_at_diff(path)
        verify_path(res, bq, succ, tgt_adj, diff)
        return res, "L[C0]=b"

    # Domino 1: q_pos >= r (covers r == 0 and any primary b-run in I_c)
    if q_pos >= r:
        c_hit = next(j for j in tgt_adj[bq] if r1[j][0] == "c")
        res = truncate_at_diff([bq] + walk_c_to_diff(c_hit))
        verify_path(res, bq, succ, tgt_adj, diff)
        return res, "Domino1_bq_in_Ic"

    # Now 0 <= q_pos < r <= kb - 1
    br = b_idxs[r - 1]
    end_br = r1[br][3] + (r1[br][2] - r1[br][1])
    t_pos = next(
        idx for idx in range(r, kb) if r1[b_idxs[idx]][1] <= end_br - 1 < r1[b_idxs[idx]][2]
    )
    bt = b_idxs[t_pos]
    br1 = b_idxs[r]
    bkb = b_idxs[-1]

    def b_path_succ(to_pos):
        p_b = [b_idxs[q_pos]]
        cur = q_pos
        while cur != to_pos:
            cur = (cur + 1) % kb
            p_b.append(b_idxs[cur])
        return p_b

    def b_path_via_bt(to_pos):
        p_b = b_path_succ(r - 1) + [bt]
        cur = t_pos
        while cur != to_pos:
            cur = (cur + 1) % kb
            p_b.append(b_idxs[cur])
        return p_b

    candidates = []

    # Family A: b_q -> ... -> (b_{r+1} | b_t | b_{k_b} via b_t) -> c-run -> direct / 1-hop / c-wrap + half-prefix
    for b_p, tag in [
        (b_path_succ(r), "br1"),
        (b_path_via_bt(t_pos), "bt"),
        (b_path_via_bt(kb - 1), "bkb_via_bt"),
    ]:
        b_end = b_p[-1]
        c_hits = [j for j in tgt_adj[b_end] if r1[j][0] == "c"]
        for ch in c_hits:
            if diff[ch]:
                candidates.append((b_p + [ch], f"direct_diff_{tag}"))
            for nxt in tgt_adj[ch]:
                if diff[nxt]:
                    candidates.append((b_p + [ch, nxt], f"one_hop_diff_{tag}"))
                if nxt == c1:
                    candidates.append((b_p + [ch] + half_prefix_walk_from_c1(), f"via_U1_c1_{tag}"))
            w_c = [ch]
            cur = ch
            while cur != c1 and not diff[cur]:
                if c1 in tgt_adj[cur]:
                    candidates.append((b_p + w_c + half_prefix_walk_from_c1(), f"c_succ_U1_{tag}"))
                cur = succ[cur]
                w_c.append(cur)
            if diff[cur]:
                candidates.append((b_p + w_c, f"c_succ_diff_{tag}"))
            else:
                candidates.append((b_p + w_c[:-1] + half_prefix_walk_from_c1(), f"c_wrap_halfpref_{tag}"))
            if ch < p:
                da = next(i for i in a_idxs if diff[i])
                lo_da, hi_da = r1[da][1], r1[da][2]
                cur = ch
                w_pc = [cur]
                while cur < p:
                    tgt = r1[cur][3]
                    t_hi = tgt + (r1[cur][2] - r1[cur][1])
                    if tgt < hi_da and t_hi > lo_da:
                        candidates.append((b_p + w_pc + [da], f"pref_c_direct_da_{tag}"))
                        break
                    nxt_c = succ[cur]
                    if nxt_c >= p or nxt_c <= cur:
                        break
                    cur = nxt_c
                    w_pc.append(cur)

    # Family B: Prefix Upper-a Lemma (for s >= 1, when b_{r+1} offers a prefix c-run c_j, j >= 2)
    s_runs = len(r1) - 1 - bkb
    if s_runs >= 1:
        b_p_r1 = b_path_succ(r)
        upper_a = [i for i in a_idxs if i > br]
        if upper_a:
            T = r1[upper_a[0]][1]
            pref_c_hits = [j for j in tgt_adj[br1] if j < p and r1[j][0] == "c"]
            for cj in pref_c_hits:
                if cj == c1:
                    continue

                def reach_interval_from_cj(L_int, R_int, allow_T_minus_1=False):
                    cur = cj
                    path_c = [cur]
                    while cur < p:
                        tgt = r1[cur][3]
                        t_hi = tgt + (r1[cur][2] - r1[cur][1])
                        if tgt < R_int and t_hi > L_int:
                            hits = [
                                a
                                for a in a_idxs
                                if r1[a][1] < min(t_hi, R_int) and r1[a][2] > max(tgt, L_int)
                            ]
                            return path_c + [hits[-1]]
                        nxt = succ[cur]
                        if nxt >= p or nxt <= cur:
                            break
                        cur = nxt
                        path_c.append(cur)
                    a_cover = None
                    for idx in range(cj + 1, p):
                        if r1[idx][0] == "a":
                            tgt = r1[idx][3]
                            t_hi = tgt + (r1[idx][2] - r1[idx][1])
                            if tgt <= L_int < t_hi:
                                a_cover = idx
                                break
                    if a_cover is None:
                        return None
                    if allow_T_minus_1 and r1[a_cover][3] == L_int and L_int > 0:
                        c_prev = a_cover - 1
                        cur = cj
                        path_c = [cur]
                        while cur != c_prev:
                            cur = succ[cur]
                            path_c.append(cur)
                        a_before = next(a for a in a_idxs if r1[a][1] <= L_int - 1 < r1[a][2])
                        return path_c + [a_before, succ[a_before]]
                    sub = reach_interval_from_cj(
                        r1[a_cover][1], r1[a_cover][2], allow_T_minus_1=False
                    )
                    if sub is None:
                        return None
                    tgt = r1[a_cover][3]
                    t_hi = tgt + (r1[a_cover][2] - r1[a_cover][1])
                    hits = [
                        a
                        for a in a_idxs
                        if r1[a][1] < min(t_hi, R_int) and r1[a][2] > max(tgt, L_int)
                    ]
                    if not hits:
                        return None
                    return sub + [hits[-1]]

                p_u = reach_interval_from_cj(T, A, allow_T_minus_1=True)
                if p_u is not None:
                    cur = p_u[-1]
                    walk_a = []
                    while cur != aka:
                        cur = succ[cur]
                        walk_a.append(cur)
                    tail, kind = half_prefix_walk_from_aka()
                    candidates.append((b_p_r1 + p_u + walk_a + tail[1:], f"PrefUpperA_{kind}"))
                if p % 2 == 0:
                    rp = p - 1
                    da = next(i for i in a_idxs if diff[i])
                    if da in tgt_adj[rp]:
                        p_rp = reach_interval_from_cj(
                            r1[rp][1], r1[rp][2], allow_T_minus_1=False
                        )
                        if p_rp is not None:
                            candidates.append((b_p_r1 + p_rp + [da], "Subcase_iii_direct_Rp"))

    best_path = None
    best_tag = None
    for cand, tag in candidates:
        tc = truncate_at_diff(cand)
        if tc is not None and (best_path is None or len(tc) < len(best_path)):
            best_path = tc
            best_tag = tag
    assert best_path is not None
    verify_path(best_path, bq, succ, tgt_adj, diff)
    return best_path, best_tag


def check_exhaustive(max_n=13):
    print("=== 1. EXHAUSTIVE PRIMITIVE CENSUS (n = 5..13, P >= A, L[C0] != b, kb >= ka,kc) ===")
    total_prim = 0
    total_pairs = 0
    total_instances = 0
    global_exact_max = -99
    global_proof_max = -99
    for n in range(5, max_n + 1):
        buckets = defaultdict(list)

        def dfs(pos, s, a_cnt, b_cnt, c_cnt, first_b):
            if pos == n:
                if a_cnt == 0 or b_cnt == 0 or c_cnt == 0 or first_b <= a_cnt:
                    return
                C0 = a_cnt + b_cnt
                if s[C0] == 1:
                    return
                ka = kb = kc = 0
                prev = -1
                for x in s:
                    if x != prev:
                        if x == 0:
                            ka += 1
                        elif x == 1:
                            kb += 1
                        else:
                            kc += 1
                        prev = x
                if kb < ka or kb < kc:
                    return
                cur = [0, a_cnt, C0]
                psi = [0] * n
                for i, x in enumerate(s):
                    psi[cur[x]] = i
                    cur[x] += 1
                x = 0
                seen = 0
                while True:
                    x = psi[x]
                    seen += 1
                    if x == 0:
                        break
                if seen != n:
                    return
                seq = []
                i = 0
                while i < n:
                    j = i + 1
                    while j < n and s[j] == s[i]:
                        j += 1
                    seq.append(("abc"[s[i]], j - i))
                    i = j
                cur_d = {"a": 0, "b": a_cnt, "c": C0}
                pos_ = 0
                brecs = []
                for ch, w in seq:
                    lo = cur_d[ch]
                    hi = lo + w
                    cur_d[ch] = hi
                    if ch == "b":
                        brecs.append((lo, hi, pos_))
                    pos_ += w
                buckets[(a_cnt, b_cnt, c_cnt, ka, kb, kc, tuple(brecs))].append(seq)
                return
            chs = (0, 1) if pos == n - 1 else (0, 1, 2)
            for ch in chs:
                s[pos] = ch
                dfs(
                    pos + 1,
                    s,
                    a_cnt + (ch == 0),
                    b_cnt + (ch == 1),
                    c_cnt + (ch == 2),
                    first_b if first_b != -1 else (pos if ch == 1 else -1),
                )

        s = [0] * n
        s[0] = 2
        dfs(1, s, 0, 0, 1, -1)
        n_prim = sum(len(v) for v in buckets.values())
        n_pairs = 0
        n_inst = 0
        n_exact_max = -99
        n_proof_max = -99
        for key, items in buckets.items():
            if len(items) < 2:
                continue
            _, _, _, ka, kb, kc, _ = key
            bud = ka + kc
            for i in range(len(items)):
                for j in range(i + 1, len(items)):
                    n_pairs += 1
                    r1, r2, by_ch, succ, tgt_adj, diff, _, _ = build_graph(items[i], items[j])
                    dist = exact_distances(r1, by_ch, succ, tgt_adj, diff)
                    for q_pos in range(kb):
                        n_inst += 1
                        ex_e = dist[by_ch["b"][q_pos]] - bud
                        path, _ = constructive_proof_path(items[i], items[j], q_pos)
                        pr_e = len(path) - bud
                        assert ex_e <= pr_e <= 2
                        if ex_e > n_exact_max:
                            n_exact_max = ex_e
                        if pr_e > n_proof_max:
                            n_proof_max = pr_e
        total_prim += n_prim
        total_pairs += n_pairs
        total_instances += n_inst
        if n_exact_max > global_exact_max:
            global_exact_max = n_exact_max
        if n_proof_max > global_proof_max:
            global_proof_max = n_proof_max
        ex_str = str(n_exact_max) if n_pairs else "-"
        pr_str = str(n_proof_max) if n_pairs else "-"
        print(
            f"  n={n:2d}: prim_cols={n_prim:4d}  pairs={n_pairs:4d}  "
            f"(pair,q)={n_inst:5d}  max_exact_exc={ex_str:>2s}  max_proof_exc={pr_str:>2s}"
        )
    print(
        f"  TOTAL n<=13: prim_cols={total_prim}, pairs={total_pairs}, "
        f"(pair,q)={total_instances}, max_exact_exc={global_exact_max}, max_proof_exc={global_proof_max}"
    )


def check_tightness_witnesses():
    from pathlib import Path
    from runpy import run_path

    print("\n=== 2. TIGHTNESS WITNESSES (EXCESS = +2 IN P >= A, L[C0] != b GAP REGIME) ===")
    root = Path(__file__).resolve().parents[2]
    model = run_path(str(root / "ternary-bucket-reachability/check.py"))
    oracle_distance = run_path(str(root / "exchange-seat-b/bucket-access/witness.py"))["distance"]
    oracle_decide = run_path(str(root / "exchange-seat-b/bucket-access/check.py"))["decide"]

    witnesses = [
        ("n=23 minimal (1,4,3)", "cccbccbaabbbbcccccbbbbb", "cccbaabccbbbbcccccbbbbb"),
        ("n=31 (1,4,3)", "cccbbbccbaabbbbccccccccccbbbbbb", "cccbbbaabccbbbbccccccccccbbbbbb"),
        (
            "n=59 (2,6,4)",
            "cccccbaabbccbbbbaabbbbbccbbbbbbbbcccccccccccccbbbbbbbbbbbbb",
            "cccccbccbbaabbbbaabbbbbccbbbbbbbbcccccccccccccbbbbbbbbbbbbb",
        ),
    ]
    for label, L1, L2 in witnesses:
        p1, p2 = is_primitive(L1), is_primitive(L2)
        assert p1 and p2
        s1, s2 = word_to_rle(L1), word_to_rle(L2)
        r1, r2, by_ch, succ, tgt_adj, diff, (A, B, C, C0, n), k1 = build_graph(s1, s2)
        P = r1[by_ch["b"][0]][3]
        assert P > A and L1[C0] != "b" and L2[C0] != "b"
        assert k1["b"] >= k1["a"] and k1["b"] >= k1["c"]
        bud = k1["a"] + k1["c"]
        dist = exact_distances(r1, by_ch, succ, tgt_adj, diff)
        best_q = max(range(k1["b"]), key=lambda q: dist[by_ch["b"][q]])
        ex_d = dist[by_ch["b"][best_q]]
        path, tag = constructive_proof_path(s1, s2, best_q)
        assert ex_d == bud + 2 and len(path) == bud + 2
        # Verify ALL primaries q
        for q in range(k1["b"]):
            pq, _ = constructive_proof_path(s1, s2, q)
            assert len(pq) <= bud + 2
        # Cross-check against published oracle (prepare + distance + adaptive decide)
        d1 = model["prepare"](L1)
        d2 = model["prepare"](L2)
        assert d1 is not None and d2 is not None
        first1, rec1, _, _ = d1
        first2, rec2, _, _ = d2
        assert first1 == first2
        q_rank = r1[by_ch["b"][best_q]][1]
        od = len(oracle_distance(first1, rec1, rec2, q_rank))
        oc = next(t for t in range(1, bud + 5) if oracle_decide(first1, [(L1, rec1), (L2, rec2)], q_rank, t))
        assert od == ex_d == oc == bud + 2, (od, ex_d, oc, bud + 2)
        print(
            f"  {label}: n={n} H=({A},{B},{C}) K=({k1['a']},{k1['b']},{k1['c']}) "
            f"P={P} C0={C0} L[C0]={L1[C0]} prim=({p1},{p2}) budget={bud} "
            f"exact_dist={ex_d} oracle_dist={od} oracle_adaptive={oc} (excess=+{ex_d - bud}) "
            f"proof_len={len(path)} branch={tag}"
        )
        print(f"    L1 = {L1}")
        print(f"    L2 = {L2}")
        print(f"    worst primary b-run #{best_q + 1} (F-rank {q_rank}), path={path}")


def check_adversarial_and_boundaries():
    print("\n=== 3. ADVERSARIAL & BOUNDARY STRESS TESTS OF ALL PROOF BRANCHES ===")
    rng = random.Random(20261211)
    checked = 0
    max_exact = -99
    max_proof = -99
    branches = defaultdict(int)
    diff_modes = defaultdict(int)

    for trial in range(60000):
        kb = rng.randint(3, 12)
        p = rng.choice([1, 2, 3, 4, 5, 6, 7, 8, 9, 10])
        pref1 = [("c" if i % 2 == 0 else "a", rng.randint(1, 25)) for i in range(p)]
        pref2 = list(pref1)
        r = rng.randint(0, kb - 1)
        gaps1 = []
        gaps2 = []
        for i in range(kb - 1):
            if i == r - 1:
                gt = rng.choice(["a", "c", "a", "c", "ac", "ca", "cac", "aca"])
            else:
                gt = rng.choice(["a", "c", "a", "c", "ac", "ca"])
            g = [(ch, rng.randint(1, 15)) for ch in gt]
            gaps1.append(g)
            gaps2.append(list(g))
        st = rng.choice(["", "", "a", "a", "a", "ca", "aca"])
        suf1 = [(ch, rng.randint(1, 25)) for ch in st]
        suf2 = list(suf1)

        # Diversify difference location: swap single gaps, reverse 2-run gap, shift in prefix, or shift in suffix
        mode = rng.choice(["swap_gap", "swap_gap", "rev_gap", "pref_shift", "suf_shift"])
        ok_diff = False
        if mode == "swap_gap":
            a_s = [i for i in range(kb - 1) if len(gaps1[i]) == 1 and gaps1[i][0][0] == "a"]
            c_s = [i for i in range(kb - 1) if len(gaps1[i]) == 1 and gaps1[i][0][0] == "c"]
            if a_s and c_s:
                i1, i2 = rng.choice(a_s), rng.choice(c_s)
                w = gaps1[i1][0][1]
                gaps1[i2] = [("c", w)]
                gaps2[i1] = [("c", w)]
                gaps2[i2] = [("a", w)]
                ok_diff = True
        elif mode == "rev_gap":
            twos = [i for i in range(kb - 1) if len(gaps1[i]) == 2]
            if twos:
                i = rng.choice(twos)
                gaps2[i] = list(reversed(gaps1[i]))
                ok_diff = True
        elif mode == "pref_shift":
            if p >= 3:
                c_pos = [j for j in range(p) if pref1[j][0] == "c"]
                j1, j2 = rng.sample(c_pos, 2)
                if pref1[j1][1] > 1:
                    d = rng.randint(1, pref1[j1][1] - 1)
                    pref2[j1] = ("c", pref1[j1][1] - d)
                    pref2[j2] = ("c", pref1[j2][1] + d)
                    ok_diff = True
        elif mode == "suf_shift":
            if len(suf1) == 3 and suf1[0][1] > 1:
                d = rng.randint(1, suf1[0][1] - 1)
                suf2[0] = ("a", suf1[0][1] - d)
                suf2[2] = ("a", suf1[2][1] + d)
                ok_diff = True
        if not ok_diff:
            continue

        g_tot = [sum(w for _, w in g) for g in gaps1]
        A = (
            sum(w for ch, w in pref1 if ch == "a")
            + sum(w for g in gaps1 for ch, w in g if ch == "a")
            + sum(w for ch, w in suf1 if ch == "a")
        )
        P = sum(w for _, w in pref1)
        if r == 0:
            b_widths = [rng.randint(1, 5) for _ in range(kb)]
            B = sum(b_widths)
            if P <= A + B:
                add = A + B - P + rng.randint(1, 5)
                pref1[0] = ("c", pref1[0][1] + add)
                pref2[0] = ("c", pref2[0][1] + add)
        else:
            if P <= A:
                lc = max(j for j in range(p) if pref1[j][0] == "c")
                add = A - P + rng.randint(1, 5)
                pref1[lc] = ("c", pref1[lc][1] + add)
                pref2[lc] = ("c", pref2[lc][1] + add)
                P += add
            delta_r = (P - A) + sum(g_tot[: r - 1])
            g_r = g_tot[r - 1]
            B_hi = rng.randint(delta_r, delta_r + g_r - 1)
            num_hi = kb - r
            if B_hi < num_hi:
                continue
            b_lo = [1]
            dc = P - A
            for i in range(1, r):
                b_lo.append(max(1, dc + rng.randint(-1, 2)))
                dc += g_tot[i - 1]
            if num_hi == 1:
                b_hi = [B_hi]
            else:
                cuts = sorted(rng.sample(range(1, B_hi), num_hi - 1))
                b_hi = (
                    [cuts[0]]
                    + [cuts[i + 1] - cuts[i] for i in range(len(cuts) - 1)]
                    + [B_hi - cuts[-1]]
                )
            b_widths = b_lo + b_hi

        def mk(pr, gs, sf):
            s = list(pr)
            for i, bw in enumerate(b_widths):
                s.append(("b", bw))
                if i < len(gs):
                    s.extend(gs[i])
            s.extend(sf)
            return s

        s1, s2 = mk(pref1, gaps1, suf1), mk(pref2, gaps2, suf2)
        if s1 == s2:
            continue
        ka = sum(1 for c, _ in s1 if c == "a")
        kc = sum(1 for c, _ in s1 if c == "c")
        if kb < ka or kb < kc:
            continue
        bud = ka + kc
        r1, r2, by_ch, succ, tgt_adj, diff, (A_, B_, C_, C0_, _), _ = build_graph(s1, s2)
        if any(r1[bi][3] <= C0_ < r1[bi][3] + (r1[bi][2] - r1[bi][1]) for bi in by_ch["b"]):
            continue
        dist = exact_distances(r1, by_ch, succ, tgt_adj, diff)
        diff_modes[mode] += 1
        for q_pos in (0, rng.randrange(kb)):
            ex_e = dist[by_ch["b"][q_pos]] - bud
            path, tag = constructive_proof_path(s1, s2, q_pos)
            pr_e = len(path) - bud
            assert ex_e <= pr_e <= 2, f"Failed: ex={ex_e}, pr={pr_e}, tag={tag}"
            if ex_e > max_exact:
                max_exact = ex_e
            if pr_e > max_proof:
                max_proof = pr_e
            branches[tag] += 1
            checked += 1

    # Engineered boundary tests:
    # (a) x_{2j-2} == A boundary with s >= 1, c_{r,>=} > 0, A_mid == 0, a_{>=j}^pre == 0
    # Prefix: c^5 a^2 c^8 (p=3, c0=5, a0=2, c1=8 => P=15).
    # Internal gaps before C0: c^1, c^1 (no a's before G_r! Wait: need L1 != L2 -> use prefix shift or c/a in G_r!)
    # Let G_r = a^1 c^5 (a_r=1, c_{r,>=}=5), suffix = a^4 -> A_ge_Gr = 5 = c0, A = 2+5 = 7 = x_2!!
    # Check P=15 > A=7, Delta_r = (15-7) + 2 = 10, pick B_hi = 11 => C0 falls in G_r after a^1 (so a_{r,<}=1, c_{r,>=}=5)!
    # Difference: reverse 2-run gap G_r? No, shift inside prefix: c^5 a^2 c^8 vs c^4 a^2 c^9!
    s1_eqA = [("c", 5), ("a", 2), ("c", 8), ("b", 1), ("c", 1), ("b", 8), ("c", 1), ("b", 9), ("a", 1), ("c", 5), ("b", 11), ("a", 4)]
    s2_eqA = [("c", 4), ("a", 2), ("c", 9), ("b", 1), ("c", 1), ("b", 8), ("c", 1), ("b", 9), ("a", 1), ("c", 5), ("b", 11), ("a", 4)]
    r1_e, _, by_e, _, _, _, (A_e, B_e, C_e, C0_e, _), k_e = build_graph(s1_eqA, s2_eqA)
    assert r1_e[2][3] == A_e, f"Expected x_2 == A ({r1_e[2][3]} vs {A_e})"
    assert not any(r1_e[bi][3] <= C0_e < r1_e[bi][3] + (r1_e[bi][2] - r1_e[bi][1]) for bi in by_e["b"])
    for q in range(k_e["b"]):
        p_e, tag_e = constructive_proof_path(s1_eqA, s2_eqA, q)
        assert len(p_e) <= k_e["a"] + k_e["c"] + 2

    # (b) Subcase (iii) p=4 even, x_3 == T (Case 2a), Da covered by R_4 = a_2!
    # Prefix: c^6 a^2 c^5 a^7 (p=4, P=20). A_mid = 4 (incl Da), A_ge_Gr = 6 = c0 (say a_star=3, tau=3).
    # Then A = 2 + 7 + 4 + 6 = 19 < P = 20, T = A - 6 = 13, x_3 = 6+2+5 = 13 == T!
    s1_sub3 = [
        ("c", 6), ("a", 2), ("c", 5), ("a", 7),
        ("b", 1), ("a", 2), ("b", 1), ("c", 2), ("b", 3), ("a", 2), ("b", 5),
        ("a", 3), ("b", 7), ("a", 3),
    ]
    s2_sub3 = [
        ("c", 6), ("a", 2), ("c", 5), ("a", 7),
        ("b", 1), ("c", 2), ("b", 1), ("a", 2), ("b", 3), ("a", 2), ("b", 5),
        ("a", 3), ("b", 7), ("a", 3),
    ]
    r1_s, _, by_s, _, _, _, (A_s, B_s, C_s, C0_s, _), k_s = build_graph(s1_sub3, s2_sub3)
    assert r1_s[3][3] == A_s - 6, "Expected x_3 == T"
    assert not any(r1_s[bi][3] <= C0_s < r1_s[bi][3] + (r1_s[bi][2] - r1_s[bi][1]) for bi in by_s["b"])
    for q in range(k_s["b"]):
        p_s, _ = constructive_proof_path(s1_sub3, s2_sub3, q)
        assert len(p_s) <= k_s["a"] + k_s["c"] + 2

    print(
        f"  Adversarial (pair,q) checked: {checked}  max_exact_exc={max_exact}  "
        f"max_proof_exc={max_proof}  failures=0"
    )
    print(f"  Difference modes tested: {dict(sorted(diff_modes.items()))}")
    print(f"  Engineered boundary checks (x_{{2j-2}}==A and Subcase iii x_3==T): PASS")
    top_b = sorted(branches.items(), key=lambda x: -x[1])[:10]
    print(f"  Top proof branches exercised: {top_b}")


if __name__ == "__main__":
    check_exhaustive(13)
    check_tightness_witnesses()
    check_adversarial_and_boundaries()
    print("\nALL CHECKS PASSED: universal pair cost <= B + 2 verified with 0 exceptions.")
