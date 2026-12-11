"""Verify pairwise B+2 bounds for a common most-expensive middle bucket b in
the complementary P < A geometry (2026-12-11-0505-seat-c-gap-pair-ceiling#1).

Proves and constructively verifies:
  - Theorem 1 (Q > C_0, Delta_q < 0): bidirectional b-bridge gives d(b_q) <= B + 1.
  - Theorem 2 (Q < C_0, k_b <= 2 k_c + 3): bidirectional b-bridge gives d(b_q) <= B + 2.
  - Theorem 3 (L[C_0] = b, all P < A): effective-prefix reduction gives d(b_q) <= B + 2
    (combining with Seat B 03:36 to close L[C_0] = b for EVERY P).
  - Theorem 3b (Q > C_0, Delta_q > 0): k_b - m <= max(k_a + 2, k_c + 1) or (P = 0, s = 0, k_a^eff >= 1)
    gives d(b_q) <= B + 2.
Also checks the two narrow remaining open slivers empirically with 0 excess >= 3 hits.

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
    assert [r for r in r1 if r[0] == "b"] == [r for r in r2 if r[0] == "b"]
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


def exact_distances(r1, succ, tgt_adj, diff):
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
    assert diff[path[-1]]
    for u, v in zip(path, path[1:]):
        assert v == succ[u] or v in tgt_adj[u], f"Illegal edge {u} -> {v}"


def constructive_p_lt_a(s1, s2, q_pos):
    """Constructive verifier for Theorems 1, 2, 3, 3b in P < A.
    Returns (covered_by_theorem, path_or_None, label).
    """
    r1, r2, by_ch, succ, tgt_adj, diff, (A, B, C, C0, n), k1 = build_graph(s1, s2)
    ka, kb, kc = k1["a"], k1["b"], k1["c"]
    bud = ka + kc
    b_idxs = by_ch["b"]
    a_idxs = by_ch["a"]
    c_idxs = by_ch["c"]
    bq = b_idxs[q_pos]
    P = r1[b_idxs[0]][3]
    Q = r1[b_idxs[-1]][3] + (r1[b_idxs[-1]][2] - r1[b_idxs[-1]][1])
    assert P < A
    deltas = [r1[bi][3] - r1[bi][1] for bi in b_idxs]
    assert all(d != 0 for d in deltas), "Zero-shift b-run violates primitivity"
    neg_cnt = sum(1 for d in deltas if d < 0)
    assert neg_cnt >= 1

    def trunc(path):
        for i, u in enumerate(path):
            if diff[u]:
                return path[: i + 1]
        return None

    def walk_succ_to_diff(start):
        cur = start
        res = [cur]
        while not diff[cur]:
            cur = succ[cur]
            res.append(cur)
        return res

    def backward_b_to_Ia(start_pos):
        # Step backward via target overlap while Delta < 0 until overlapping an a-run
        cur_pos = start_pos
        path = [b_idxs[cur_pos]]
        while True:
            u = b_idxs[cur_pos]
            a_hits = [j for j in tgt_adj[u] if r1[j][0] == "a"]
            if a_hits:
                return path, a_hits[0]
            # Must overlap an earlier b-run
            prev_b = next(j for j in range(cur_pos) if b_idxs[j] in tgt_adj[u])
            cur_pos = prev_b
            path.append(b_idxs[cur_pos])

    def b_fwd_path(from_pos, to_pos):
        res = [b_idxs[from_pos]]
        cur = from_pos
        while cur != to_pos:
            cur = (cur + 1) % kb
            res.append(b_idxs[cur])
        return res

    # Case I: Q < C0 (neg_cnt == kb)
    if Q < C0:
        assert neg_cnt == kb
        if kb <= 2 * kc + 3:
            bp1, a1_hit = backward_b_to_Ia(q_pos)
            p1 = trunc(bp1 + walk_succ_to_diff(a1_hit))
            bp2 = b_fwd_path(q_pos, 0)
            a2_hit = next(j for j in tgt_adj[b_idxs[0]] if r1[j][0] == "a")
            p2 = trunc(bp2 + walk_succ_to_diff(a2_hit))
            best = p1 if len(p1) <= len(p2) else p2
            verify_path(best, bq, succ, tgt_adj, diff)
            assert len(best) <= bud + 2
            return True, best, "Thm2_Q<C0_bidir"
        return False, None, "OpenSliver1_Q<C0_large_kb"

    # Case II: Q > C0 (at least one b-run in I_c)
    assert Q > C0
    if deltas[q_pos] < 0:
        # Theorem 1: excess <= 1 universally!
        bp1, a_hit = backward_b_to_Ia(q_pos)
        p1 = trunc(bp1 + walk_succ_to_diff(a_hit))
        bp2 = b_fwd_path(q_pos, kb - 1)
        c_hit = next(j for j in tgt_adj[b_idxs[-1]] if r1[j][0] == "c")
        p2 = trunc(bp2 + walk_succ_to_diff(c_hit))
        best = p1 if len(p1) <= len(p2) else p2
        verify_path(best, bq, succ, tgt_adj, diff)
        assert len(best) <= bud + 1
        return True, best, "Thm1_Delta<0_exc<=1"

    # Now Q > C0 and deltas[q_pos] > 0 (q_pos >= neg_cnt)
    # Check if bq itself lies in I_c
    if r1[bq][3] + (r1[bq][2] - r1[bq][1]) > C0:
        c_hit = next(j for j in tgt_adj[bq] if r1[j][0] == "c")
        p_ic = trunc([bq] + walk_succ_to_diff(c_hit))
        verify_path(p_ic, bq, succ, tgt_adj, diff)
        assert len(p_ic) <= bud
        return True, p_ic, "Thm3_bq_in_Ic"

    # Check if L[C0] == 'b' (Theorem 3: Effective-Prefix Reduction!)
    c0_b_pos = next(
        (idx for idx, bi in enumerate(b_idxs) if r1[bi][3] <= C0 < r1[bi][3] + (r1[bi][2] - r1[bi][1])),
        None,
    )
    if c0_b_pos is not None:
        assert c0_b_pos >= q_pos
        da = next(i for i in a_idxs if diff[i])
        lo_da, hi_da = r1[da][1], r1[da][2]
        pm1_idx = b_idxs[neg_cnt]  # first positive-shift b-run
        cov = next(
            i for i in range(pm1_idx) if r1[i][3] < hi_da and r1[i][3] + (r1[i][2] - r1[i][1]) > lo_da
        )
        if r1[cov][0] == "b":
            cov_b_pos = b_idxs.index(cov)
            path = trunc(b_fwd_path(q_pos, cov_b_pos) + [da])
        elif r1[cov][0] == "c":
            bp = b_fwd_path(q_pos, c0_b_pos)
            cur = c_idxs[0]
            wc = [cur]
            while cur != cov:
                cur = succ[cur]
                wc.append(cur)
            path = trunc(bp + wc + [da])
        else:
            # a-run in effective prefix
            if P == 0:
                bp = b_fwd_path(q_pos, 0)
                cur = a_idxs[0]
                wa = [cur]
                while cur != cov:
                    cur = succ[cur]
                    wa.append(cur)
                path = trunc(bp + wa + [da])
            else:
                bp = b_fwd_path(q_pos, c0_b_pos)
                cur = a_idxs[0]
                wa = [c_idxs[0], cur]
                while cur != cov:
                    cur = succ[cur]
                    wa.append(cur)
                path = trunc(bp + wa + [da])
        verify_path(path, bq, succ, tgt_adj, diff)
        assert len(path) <= bud + 2
        return True, path, "Thm3_L[C0]=b_effpref"

    # Theorem 3b: Q > C0, Delta_q > 0, L[C0] != b
    kb_prime = kb - neg_cnt
    if kb_prime <= max(ka + 2, kc + 1):
        bp_c = b_fwd_path(q_pos, kb - 1)
        c_hit = next(j for j in tgt_adj[b_idxs[-1]] if r1[j][0] == "c")
        pc = trunc(bp_c + walk_succ_to_diff(c_hit))
        bp_a = b_fwd_path(q_pos, 0)
        a_hit = next(j for j in tgt_adj[b_idxs[0]] if r1[j][0] == "a")
        pa = trunc(bp_a + walk_succ_to_diff(a_hit))
        best = pc if len(pc) <= len(pa) else pa
        verify_path(best, bq, succ, tgt_adj, diff)
        assert len(best) <= bud + 2
        return True, best, "Thm3b_kbprime_bound"

    # Also P == 0, s == 0: closed for ka_eff >= 1 (effective-prefix wrap) AND for ka_eff == 0, kc_eff == 1 (Round 4 s=0 argument)!
    s_runs = len(r1) - 1 - b_idxs[-1]
    pm1_idx = b_idxs[neg_cnt]
    ka_eff = sum(1 for i in range(pm1_idx) if r1[i][0] == "a")
    kc_eff = sum(1 for i in range(pm1_idx) if r1[i][0] == "c")
    if P == 0 and s_runs == 0 and (ka_eff >= 1 or kc_eff == 1):
        cands = []
        da = next(i for i in a_idxs if diff[i])
        lo_da, hi_da = r1[da][1], r1[da][2]
        cov = next(
            i for i in range(pm1_idx) if r1[i][3] < hi_da and r1[i][3] + (r1[i][2] - r1[i][1]) > lo_da
        )
        if r1[cov][0] == "b":
            cands.append(trunc(b_fwd_path(q_pos, b_idxs.index(cov)) + [da]))
        elif r1[cov][0] == "a":
            bp = b_fwd_path(q_pos, 0)
            cur = a_idxs[0]
            wa = [cur]
            while cur != cov:
                cur = succ[cur]
                wa.append(cur)
            cands.append(trunc(bp + wa + [da]))
        else:
            bp = b_fwd_path(q_pos, kb - 1)
            cur = c_idxs[0]
            wc = [c_idxs[-1], cur]
            while cur != cov:
                cur = succ[cur]
                wc.append(cur)
            cands.append(trunc(bp + wc + [da]))
        # Round 4 s=0 shortcuts (b_r -> b_t, b_{r+1} -> c_1 or G_r, and 1-hop diff from b_{k_b}/b_{r+1})
        r_ic = sum(1 for bi in b_idxs if r1[bi][3] + (r1[bi][2] - r1[bi][1]) <= C0)
        br = b_idxs[r_ic - 1]
        end_br = r1[br][3] + (r1[br][2] - r1[br][1])
        t_pos = next(
            idx for idx in range(r_ic, kb) if r1[b_idxs[idx]][1] <= end_br - 1 < r1[b_idxs[idx]][2]
        )
        b_paths = [b_fwd_path(q_pos, r_ic), b_fwd_path(q_pos, kb - 1)]
        if q_pos <= r_ic - 1:
            b_paths.append(b_fwd_path(q_pos, r_ic - 1) + b_fwd_path(t_pos, kb - 1))
        for bp in b_paths:
            for ch in [j for j in tgt_adj[bp[-1]] if r1[j][0] == "c"]:
                if diff[ch]:
                    cands.append(trunc(bp + [ch]))
                if da in tgt_adj[ch]:
                    cands.append(trunc(bp + [ch, da]))
                for nxt in tgt_adj[ch]:
                    if diff[nxt]:
                        cands.append(trunc(bp + [ch, nxt]))
                    if da in tgt_adj[nxt]:
                        cands.append(trunc(bp + [ch, nxt, da]))
        best = min((c for c in cands if c is not None), key=len)
        verify_path(best, bq, succ, tgt_adj, diff)
        assert len(best) <= bud + 2
        return True, best, "Thm3b_P0_s0_effpref"

    return False, None, "OpenSliver2_Q>C0_gap_large_kbprime"


def check_exhaustive(max_n=12):
    print("=== 1. EXHAUSTIVE PRIMITIVE CENSUS (n = 5..12, P < A, common most-expensive b) ===")
    tot_pairs = 0
    tot_inst = 0
    covered_inst = 0
    sliver_inst = 0
    global_max = -99
    thm_counts = defaultdict(int)
    for n in range(5, max_n + 1):
        buckets = defaultdict(list)

        def dfs(pos, s, a_cnt, b_cnt, c_cnt, first_b):
            if pos == n:
                if a_cnt == 0 or b_cnt == 0 or c_cnt == 0 or first_b == -1 or first_b >= a_cnt:
                    return
                C0 = a_cnt + b_cnt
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
            chs = (1, 2) if pos == 0 else ((0, 1) if pos == n - 1 else (0, 1, 2))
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
        dfs(0, s, 0, 0, 0, -1)
        n_pairs = 0
        n_inst = 0
        n_cov = 0
        n_max = -99
        for key, items in buckets.items():
            if len(items) < 2:
                continue
            _, _, _, ka, kb, kc, _ = key
            bud = ka + kc
            for i in range(len(items)):
                for j in range(i + 1, len(items)):
                    n_pairs += 1
                    r1, r2, by_ch, succ, tgt_adj, diff, _, _ = build_graph(items[i], items[j])
                    dist = exact_distances(r1, succ, tgt_adj, diff)
                    for q_pos in range(kb):
                        n_inst += 1
                        ex_e = dist[by_ch["b"][q_pos]] - bud
                        assert ex_e <= 2
                        if ex_e > n_max:
                            n_max = ex_e
                        cov, path, label = constructive_p_lt_a(items[i], items[j], q_pos)
                        thm_counts[label] += 1
                        if cov:
                            n_cov += 1
                            assert len(path) - bud <= 2
                        else:
                            sliver_inst += 1
        tot_pairs += n_pairs
        tot_inst += n_inst
        covered_inst += n_cov
        if n_max > global_max:
            global_max = n_max
        ms = str(n_max) if n_pairs else "-"
        print(
            f"  n={n:2d}: pairs={n_pairs:5d}  (pair,q)={n_inst:5d}  "
            f"proved_covered={n_cov:5d}  max_exact_exc={ms:>2s}"
        )
    print(
        f"  TOTAL n<=12: pairs={tot_pairs}, (pair,q)={tot_inst}, "
        f"proved_covered={covered_inst} ({100.0*covered_inst/tot_inst:.2f}%), "
        f"open_slivers={sliver_inst}, max_exact_exc={global_max}"
    )
    print(f"  Theorem breakdown: {dict(sorted(thm_counts.items()))}")


def check_witness():
    print("\n=== 2. PRIMITIVE P < A TIGHTNESS WITNESS (SEPARATING Delta_q < 0 VS Delta_q > 0) ===")
    root = Path(__file__).resolve().parents[2]
    model = run_path(str(root / "ternary-bucket-reachability/check.py"))
    oracle_distance = run_path(str(root / "exchange-seat-b/bucket-access/witness.py"))["distance"]
    oracle_decide = run_path(str(root / "exchange-seat-b/bucket-access/check.py"))["decide"]

    L1 = "bccccbabccbbaabbbbcccccccccbbbbbb"
    L2 = "bccccbabaabbccbbbbcccccccccbbbbbb"
    assert is_primitive(L1) and is_primitive(L2)
    s1, s2 = word_to_rle(L1), word_to_rle(L2)
    r1, r2, by_ch, succ, tgt_adj, diff, (A, B, C, C0, n), k1 = build_graph(s1, s2)
    bud = k1["a"] + k1["c"]
    dist = exact_distances(r1, succ, tgt_adj, diff)
    d1 = model["prepare"](L1)
    d2 = model["prepare"](L2)
    first1, rec1, _, _ = d1
    _, rec2, _, _ = d2

    print(
        f"  n={n} H=({A},{B},{C}) K=({k1['a']},{k1['b']},{k1['c']}) P=0 A={A} C0={C0} "
        f"L[C0]={L1[C0]} budget={bud} prim=(True,True)"
    )
    print(f"    L1 = {L1}")
    print(f"    L2 = {L2}")
    for q_pos, bi in enumerate(by_ch["b"]):
        q_rank = r1[bi][1]
        delta = r1[bi][3] - r1[bi][1]
        ex_d = dist[bi]
        od = len(oracle_distance(first1, rec1, rec2, q_rank))
        oc = next(t for t in range(1, bud + 5) if oracle_decide(first1, [(L1, rec1), (L2, rec2)], q_rank, t))
        cov, path, label = constructive_p_lt_a(s1, s2, q_pos)
        assert ex_d == od == oc
        assert cov and len(path) <= bud + 2
        if delta < 0:
            assert ex_d <= bud + 1
        print(
            f"    b_{q_pos + 1} (F-rank {q_rank:2d}, Delta={delta:+3d}): "
            f"exact={ex_d} oracle_dist={od} oracle_adaptive={oc} (excess={ex_d - bud:+d}) "
            f"proof_len={len(path)} ({label})"
        )


def check_adversarial_and_slivers():
    print("\n=== 3. ADVERSARIAL STRESS TESTS ACROSS P < A & BOTH OPEN SLIVERS ===")
    rng = random.Random(20261211)
    checked = 0
    proved = 0
    sliver1 = 0
    sliver2 = 0
    max_all = -99
    max_s1 = -99
    max_s2 = -99

    for trial in range(45000):
        kb = rng.randint(4, 12)
        mode = rng.choice(["general", "sliver1", "sliver2", "c0_in_b"])
        if mode == "sliver1":
            # Force Q < C0 with k_b >= 2*k_c + 4 (k_c = 1 or 2, k_b >= 6)
            kb = rng.randint(6, 11)
            kc = rng.choice([1, 2])
            ka = kb - kc
            p = 0
            pref1, pref2 = [], []
            gl = ["a"] * (ka - 1) + ["c"] * kc
            rng.shuffle(gl)
            gw = [rng.randint(1, 8) for _ in range(kb - 1)]
            ai = rng.choice([i for i, ch in enumerate(gl) if ch == "a"])
            ci = rng.choice([i for i, ch in enumerate(gl) if ch == "c"])
            gw[ci] = gw[ai]
            gl2 = list(gl)
            gl2[ai], gl2[ci] = gl2[ci], gl2[ai]
            gaps1 = [[(gl[i], gw[i])] for i in range(kb - 1)]
            gaps2 = [[(gl2[i], gw[i])] for i in range(kb - 1)]
            C_tot = sum(gw[i] for i in range(kb - 1) if gl[i] == "c")
            tau = C_tot + rng.randint(1, 15)
            suf1 = [("a", tau)]
            suf2 = [("a", tau)]
            A_tot = sum(gw[i] for i in range(kb - 1) if gl[i] == "a") + tau
            # Decreasing b_widths to maximize backward bridge
            deltas = []
            cur = -A_tot
            for i in range(kb):
                deltas.append(cur)
                if i < kb - 1:
                    cur += gw[i]
            if deltas[-1] >= 0:
                continue
            bw = [1] * kb
            bw[-1] = rng.randint(1, 3)
            for i in range(kb - 2, -1, -1):
                bw[i] = max(1, -deltas[i + 1] + rng.randint(-1, 2))
        else:
            p = rng.choice([0, 0, 1, 2, 3])
            pref1 = [("c" if i % 2 == 0 else "a", rng.randint(1, 10)) for i in range(p)]
            pref2 = list(pref1)
            gaps1 = []
            gaps2 = []
            for _ in range(kb - 1):
                gt = rng.choice(["a", "c", "a", "c", "ac", "ca"]) if mode == "general" else rng.choice(["a", "c"])
                g = [(ch, rng.randint(1, 10)) for ch in gt]
                gaps1.append(g)
                gaps2.append(list(g))
            a_s = [i for i in range(kb - 1) if len(gaps1[i]) == 1 and gaps1[i][0][0] == "a"]
            c_s = [i for i in range(kb - 1) if len(gaps1[i]) == 1 and gaps1[i][0][0] == "c"]
            if not a_s or not c_s:
                continue
            i1, i2 = rng.choice(a_s), rng.choice(c_s)
            w = gaps1[i1][0][1]
            gaps1[i2] = [("c", w)]
            gaps2[i1] = [("c", w)]
            gaps2[i2] = [("a", w)]
            st = rng.choice(["", "a", "a", "ca"]) if mode != "c0_in_b" else rng.choice(["", "a"])
            suf1 = [(ch, rng.randint(1, 12)) for ch in st]
            suf2 = list(suf1)
            A_tot = (
                sum(w for ch, w in pref1 if ch == "a")
                + sum(w for g in gaps1 for ch, w in g if ch == "a")
                + sum(w for ch, w in suf1 if ch == "a")
            )
            P_tot = sum(w for _, w in pref1)
            if P_tot >= A_tot:
                continue
            if mode == "sliver2":
                # Force Delta_2 > 0, Q > C0, L[C0] != b
                if gaps1[0][0][0] == "c":
                    g0_need = A_tot - P_tot + rng.randint(1, 5)
                    if gaps1[0] == gaps2[0] and gaps1[0][0][1] < g0_need:
                        gaps1[0] = [("c", g0_need)]
                        gaps2[0] = [("c", g0_need)]
                bw = [rng.randint(1, 3), 1]
                dc = (P_tot - A_tot) + sum(w for _, w in gaps1[0])
                for i in range(2, kb):
                    bw.append(max(1, dc + rng.randint(0, 2)))
                    if i - 1 < len(gaps1):
                        dc += sum(w for _, w in gaps1[i - 1])
            else:
                bw = [rng.randint(1, 20) for _ in range(kb)]

        def mk(pr, gs, sf):
            s = list(pr)
            for i, b in enumerate(bw):
                s.append(("b", b))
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
        r1, r2, by_ch, succ, tgt_adj, diff, (A_, B_, C_, C0_, _), _ = build_graph(s1, s2)
        if r1[by_ch["b"][0]][3] >= A_:
            continue
        if any(r1[bi][3] == r1[bi][1] for bi in by_ch["b"]):
            continue
        bud = ka + kc
        dist = exact_distances(r1, succ, tgt_adj, diff)
        for q_pos in (0, min(1, kb - 1), rng.randrange(kb)):
            ex_e = dist[by_ch["b"][q_pos]] - bud
            assert ex_e <= 2, f"EXCESS >= 3 FOUND: exc={ex_e}, s1={s1}, s2={s2}, q={q_pos}"
            cov, path, label = constructive_p_lt_a(s1, s2, q_pos)
            checked += 1
            if ex_e > max_all:
                max_all = ex_e
            if cov:
                proved += 1
                assert len(path) - bud <= 2
            elif label == "OpenSliver1_Q<C0_large_kb":
                sliver1 += 1
                if ex_e > max_s1:
                    max_s1 = ex_e
            else:
                sliver2 += 1
                if ex_e > max_s2:
                    max_s2 = ex_e

    print(
        f"  Adversarial (pair,q) checked: {checked}  proved_covered={proved}  "
        f"sliver1(Q<C0,kb>=2kc+4)={sliver1} (max_exc={max_s1})  "
        f"sliver2(Q>C0,Delta>0,gap,large_kb')={sliver2} (max_exc={max_s2})"
    )
    print(f"  Global max exact excess across all adversarial tests: {max_all}  failures=0")


if __name__ == "__main__":
    check_exhaustive(12)
    check_witness()
    check_adversarial_and_slivers()
    print("\nALL CHECKS PASSED: Theorems 1-3b verified constructively with 0 failures; 0 excess >= 3 found.")
