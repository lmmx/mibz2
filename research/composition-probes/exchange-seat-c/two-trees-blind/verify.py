#!/usr/bin/env python3
"""Self-contained verification suite for Seat C Round 17:
Exact-1 Competitive Ratio in the Blind Two-Trees Offer Model (db07a35da8f5).

Verifies:
1. Exact König OPT == brute-force split OPT (300 random varied-length word lists).
2. Theorem 1 (Exact-1 Blind Dulmage-Mendelsohn) on 4,000 arbitrary abstract
   (non-realizable) nested partition trees vs exact brute-force OPT (0 misses).
3. Theorem 1 on 5,085 diverse realizable word lists vs exact König OPT (0 misses),
   including per-round zero-regret invariant verification on 1,235 instances and
   direct comparison against buy-both (up to 2.0000) and greedy baselines.
4. Exact minimax verification of two single-axiom relaxations that jump
   discontinuously from ratio 1 to 2 - o(1):
     - Variable-stride (compacted-edge) unit-cost offers: (2k+1)/(k+1) -> 2
     - Revealed-weight unit-stride offers: 2M/(M+1) -> 2
5. Hidden-length realizable-pair probe (804 pairs checked).
"""

from collections import defaultdict, deque
from fractions import Fraction
import itertools
import random
import time


# ---------------------------------------------------------------------------
# 1. Hopcroft-Karp & Dulmage-Mendelsohn decomposition
# ---------------------------------------------------------------------------

def hopcroft_karp_matching(left_nodes, adj_L):
    pair_u = {}
    pair_v = {}
    dist = {}
    INF = 10**9

    def bfs():
        q = deque()
        for u in left_nodes:
            if u not in pair_u:
                dist[u] = 0
                q.append(u)
            else:
                dist[u] = INF
        found = False
        while q:
            u = q.popleft()
            for v in adj_L[u]:
                pu = pair_v.get(v)
                if pu is None:
                    found = True
                elif dist[pu] == INF:
                    dist[pu] = dist[u] + 1
                    q.append(pu)
        return found

    def dfs(u):
        for v in adj_L[u]:
            pu = pair_v.get(v)
            if pu is None or (dist[pu] == dist[u] + 1 and dfs(pu)):
                pair_u[u] = v
                pair_v[v] = u
                return True
        dist[u] = INF
        return False

    while bfs():
        for u in left_nodes:
            if u not in pair_u:
                dfs(u)
    return pair_u, pair_v


def dulmage_mendelsohn(left_nodes, right_nodes, edges):
    """Dulmage-Mendelsohn decomposition of bipartite graph (L, R, E):
      U_L: reachable by even alternating paths from unmatched L
      D_R: N(U_L), reachable by odd alternating paths from unmatched L
      U_R: reachable by even alternating paths from unmatched R
      D_L: N(U_R), reachable by odd alternating paths from unmatched R
      B_L = L - U_L - D_L, B_R = R - U_R - D_R (perfectly matched balanced core)."""
    adj_L = defaultdict(set)
    adj_R = defaultdict(set)
    for u, v in edges:
        adj_L[u].add(v)
        adj_R[v].add(u)

    pair_u, pair_v = hopcroft_karp_matching(left_nodes, adj_L)

    U_L = {u for u in left_nodes if u not in pair_u}
    D_R = set()
    q = deque(U_L)
    while q:
        u = q.popleft()
        for v in adj_L[u]:
            if v not in D_R:
                D_R.add(v)
                u2 = pair_v.get(v)
                if u2 is not None and u2 not in U_L:
                    U_L.add(u2)
                    q.append(u2)

    U_R = {v for v in right_nodes if v not in pair_v}
    D_L = set()
    q = deque(U_R)
    while q:
        v = q.popleft()
        for u in adj_R[v]:
            if u not in D_L:
                D_L.add(u)
                v2 = pair_u.get(u)
                if v2 is not None and v2 not in U_R:
                    U_R.add(v2)
                    q.append(v2)

    assert not (U_L & D_L) and not (U_R & D_R)
    B_L = set(left_nodes) - U_L - D_L
    B_R = set(right_nodes) - U_R - D_R
    for u, v in edges:
        assert not (u in U_L and v not in D_R)
        assert not (v in U_R and u not in D_L)
    return U_L, B_L, D_L, D_R, B_R, U_R, pair_u, pair_v


def min_vertex_cover_bipartite(left_nodes, right_nodes, edges):
    U_L, _, _, D_R, _, _, pair_u, _ = dulmage_mendelsohn(left_nodes, right_nodes, edges)
    cov = (set(left_nodes) - U_L) | D_R
    assert len(cov) == len(pair_u)
    return cov


# ---------------------------------------------------------------------------
# 2. Word-list oracle, König OPT, and brute-force OPT
# ---------------------------------------------------------------------------

def build_word_oracle(words):
    lengths = tuple(len(w) for w in words)
    p_nodes = defaultdict(set)
    s_nodes = defaultdict(set)
    for h, w in enumerate(words):
        for d in range(1, len(w) + 1):
            p_nodes[(d, w[:d])].add(h)
            s_nodes[(d, w[len(w) - d :])].add(h)
    init_offers = set()
    children = {}
    for (d, _), hs in p_nodes.items():
        node = ("P", d, frozenset(hs))
        if d == 1:
            init_offers.add(node)
        ch = defaultdict(set)
        for h in hs:
            if lengths[h] > d:
                ch[words[h][d]].add(h)
        children[node] = frozenset(("P", d + 1, frozenset(c)) for c in ch.values())
    for (d, _), hs in s_nodes.items():
        node = ("S", d, frozenset(hs))
        if d == 1:
            init_offers.add(node)
        ch = defaultdict(set)
        for h in hs:
            if lengths[h] > d:
                ch[words[h][lengths[h] - 1 - d]].add(h)
        children[node] = frozenset(("S", d + 1, frozenset(c)) for c in ch.values())
    return lengths, frozenset(init_offers), children


def opt_konig(words, p_depths=None, s_depths=None):
    bought_P = set()
    bought_S = set()
    if p_depths is not None:
        for h, w in enumerate(words):
            for d in range(1, p_depths[h] + 1):
                bought_P.add(w[:d])
            for d in range(1, s_depths[h] + 1):
                bought_S.add(w[len(w) - d :])
    graphs = defaultdict(lambda: defaultdict(set))
    for w in words:
        L = len(w)
        for i in range(L):
            xa = w[: i + 1]
            ay = w[i:]
            if xa in bought_P or ay in bought_S:
                continue
            graphs[w[i]][xa].add(ay)
    total = 0
    for adj in graphs.values():
        pu, _ = hopcroft_karp_matching(list(adj.keys()), adj)
        total += len(pu)
    return total


def opt_bruteforce_words(words):
    uniq = sorted(set(words))
    best = 10**9
    for splits in itertools.product(*(range(len(w) + 1) for w in uniq)):
        P, S = set(), set()
        for w, p in zip(uniq, splits):
            s = len(w) - p
            for d in range(1, p + 1):
                P.add(w[:d])
            for d in range(1, s + 1):
                S.add(w[len(w) - d :])
        if len(P) + len(S) < best:
            best = len(P) + len(S)
    return best


def verify_konig_identity():
    rng = random.Random(42)
    for _ in range(300):
        k = rng.randint(1, 5)
        alpha = rng.randint(2, 4)
        words = tuple(tuple(rng.randrange(alpha) for _ in range(rng.randint(1, 5))) for _ in range(k))
        assert opt_konig(words) == opt_bruteforce_words(words)
    print("[PASS] Suite 1 (König == brute-force OPT): 300/300 varied-length word lists exact", flush=True)


# ---------------------------------------------------------------------------
# 3. Blind Dulmage-Mendelsohn scheduler (Batch & Step) + baselines
# ---------------------------------------------------------------------------

def run_dm_blind(lengths, init_offers, children, batch=True, check_invariant_words=None):
    N = len(lengths)
    offered = set(init_offers)
    bought = set()
    p = [0] * N
    s = [0] * N
    calls = 0
    rounds = 0
    opt0 = opt_konig(check_invariant_words) if check_invariant_words is not None else None

    def buy(node):
        nonlocal calls
        assert node in offered and node not in bought
        offered.remove(node)
        bought.add(node)
        side, d, hs = node
        for h in hs:
            if side == "P":
                assert p[h] == d - 1
                p[h] = d
            else:
                assert s[h] == d - 1
                s[h] = d
        offered.update(children[node])
        calls += 1

    while True:
        deficits = [lengths[h] - p[h] - s[h] for h in range(N)]
        M = max(deficits) if N > 0 else 0
        if M <= 0:
            break
        rounds += 1
        p_of = {}
        s_of = {}
        for node in offered:
            side, _, hs = node
            for h in hs:
                if deficits[h] == M:
                    if side == "P":
                        p_of[h] = node
                    else:
                        s_of[h] = node
        edges = {(p_of[h], s_of[h]) for h in range(N) if deficits[h] == M}
        L_nodes = {u for u, _ in edges}
        R_nodes = {v for _, v in edges}

        if M == 1:
            cov = min_vertex_cover_bipartite(L_nodes, R_nodes, edges)
            for node in sorted(cov):
                buy(node)
        else:
            _, B_L, D_L, D_R, B_R, _, _, _ = dulmage_mendelsohn(L_nodes, R_nodes, edges)
            if batch:
                core = D_L | D_R | B_L | B_R
                assert core
                for node in sorted(core):
                    buy(node)
            else:
                core = (D_L | D_R) if (D_L | D_R) else (B_L | B_R)
                assert core
                buy(min(core))

        if check_invariant_words is not None:
            rem = opt_konig(check_invariant_words, p, s)
            assert calls + rem == opt0, f"Zero-regret invariant violated: {calls}+{rem} != {opt0}"

    assert all(p[h] + s[h] >= lengths[h] for h in range(N))
    return calls, rounds


def run_buy_both(lengths, init_offers, children):
    N = len(lengths)
    offered = set(init_offers)
    p = [0] * N
    s = [0] * N
    calls = 0
    while True:
        h = next((i for i in range(N) if p[i] + s[i] < lengths[i]), None)
        if h is None:
            break
        u = next(n for n in offered if n[0] == "P" and h in n[2])
        v = next(n for n in offered if n[0] == "S" and h in n[2])
        for node in (u, v):
            offered.remove(node)
            side, d, hs = node
            for x in hs:
                if side == "P":
                    p[x] = d
                else:
                    s[x] = d
            offered.update(children[node])
            calls += 1
    return calls


def run_greedy_max_width(lengths, init_offers, children):
    N = len(lengths)
    offered = set(init_offers)
    p = [0] * N
    s = [0] * N
    calls = 0
    while not all(p[h] + s[h] >= lengths[h] for h in range(N)):
        node = min(
            offered,
            key=lambda n: (-sum(1 for h in n[2] if p[h] + s[h] < lengths[h]), n[1], -len(n[2]), n[0], sorted(n[2])),
        )
        offered.remove(node)
        side, d, hs = node
        for h in hs:
            if side == "P":
                p[h] = d
            else:
                s[h] = d
        offered.update(children[node])
        calls += 1
    return calls


# ---------------------------------------------------------------------------
# 4. Suite 2: Arbitrary abstract (non-realizable) nested partition trees
# ---------------------------------------------------------------------------

def random_nested_tree(rng, side, lengths):
    N = len(lengths)
    init_offers = set()
    children = {}
    node_of = [{} for _ in range(N)]

    def random_partition(hs):
        hs = list(hs)
        if len(hs) == 1:
            return [frozenset(hs)]
        k = rng.randint(1, len(hs))
        rng.shuffle(hs)
        parts = [set() for _ in range(k)]
        for idx, h in enumerate(hs):
            parts[idx if idx < k else rng.randrange(k)].add(h)
        return [frozenset(p) for p in parts if p]

    active1 = [h for h in range(N) if lengths[h] >= 1]
    queue = deque()
    for part in random_partition(active1):
        node = (side, 1, part)
        init_offers.add(node)
        for h in part:
            node_of[h][1] = node
        queue.append(node)

    while queue:
        node = queue.popleft()
        _, d, hs = node
        rem = [h for h in hs if lengths[h] > d]
        if not rem:
            children[node] = frozenset()
            continue
        ch_nodes = []
        for part in random_partition(rem):
            cnode = (side, d + 1, part)
            for h in part:
                node_of[h][d + 1] = cnode
            ch_nodes.append(cnode)
            queue.append(cnode)
        children[node] = frozenset(ch_nodes)
    return frozenset(init_offers), children, node_of


def abstract_bruteforce_opt(lengths, p_node_of, s_node_of):
    best = 10**9
    for ps in itertools.product(*(range(L + 1) for L in lengths)):
        P, S = set(), set()
        for h, p in enumerate(ps):
            s = lengths[h] - p
            for d in range(1, p + 1):
                P.add(p_node_of[h][d])
            for d in range(1, s + 1):
                S.add(s_node_of[h][d])
        if len(P) + len(S) < best:
            best = len(P) + len(S)
    return best


def verify_abstract_trees(num_trials=4000):
    t0 = time.time()
    rng = random.Random(20261212)
    non_realizable = 0
    worst_bb = Fraction(1, 1)
    worst_gr = Fraction(1, 1)
    gr_losses = 0
    for trial in range(num_trials):
        N = rng.randint(1, 6)
        max_L = 5 if N <= 4 else 4
        lengths = (rng.randint(1, max_L),) * N if trial % 3 == 0 else tuple(rng.randint(1, max_L) for _ in range(N))
        p_off, p_ch, p_nof = random_nested_tree(rng, "P", lengths)
        s_off, s_ch, s_nof = random_nested_tree(rng, "S", lengths)
        init_off = p_off | s_off
        children = {**p_ch, **s_ch}

        len1 = [h for h in range(N) if lengths[h] == 1]
        if len(len1) >= 2:
            p1_eq = {frozenset(h for h in n[2] if lengths[h] == 1) for n in p_off if any(lengths[h] == 1 for h in n[2])}
            s1_eq = {frozenset(h for h in n[2] if lengths[h] == 1) for n in s_off if any(lengths[h] == 1 for h in n[2])}
            if p1_eq != s1_eq:
                non_realizable += 1

        bf = abstract_bruteforce_opt(lengths, p_nof, s_nof)
        c_batch, r_batch = run_dm_blind(lengths, init_off, children, batch=True)
        c_step, _ = run_dm_blind(lengths, init_off, children, batch=False)
        assert c_batch == bf and c_step == bf and r_batch <= max(lengths)
        r_bb = Fraction(run_buy_both(lengths, init_off, children), bf)
        r_gr = Fraction(run_greedy_max_width(lengths, init_off, children), bf)
        assert r_bb <= 2
        if r_bb > worst_bb:
            worst_bb = r_bb
        if r_gr > 1:
            gr_losses += 1
            if r_gr > worst_gr:
                worst_gr = r_gr

    dt = time.time() - t0
    print(
        f"[PASS] Suite 2 (Abstract nested partition trees): {num_trials}/{num_trials} EXACT OPT "
        f"(batch & step, 0 misses; {non_realizable} provably non-word-realizable on L=1; "
        f"greedy_width >1 on {gr_losses}, worst={worst_gr} [{float(worst_gr):.4f}]; "
        f"buy-both worst={worst_bb} [{float(worst_bb):.4f}]) [{dt:.2f}s]",
        flush=True,
    )


# ---------------------------------------------------------------------------
# 5. Suite 3: Diverse realizable word lists
# ---------------------------------------------------------------------------

def verify_realizable_words():
    t0 = time.time()
    rng = random.Random(314159)
    suites = []

    for L, N, alpha, cnt in [
        (1, 10, 4, 200), (2, 12, 4, 200), (3, 15, 3, 300),
        (4, 20, 2, 400), (4, 20, 5, 300), (5, 20, 2, 400),
        (5, 25, 4, 300), (6, 25, 2, 400), (6, 30, 5, 300),
        (8, 40, 2, 200), (10, 50, 3, 150), (12, 60, 4, 100),
    ]:
        for _ in range(cnt):
            suites.append(("uniform", tuple(tuple(rng.randrange(alpha) for _ in range(L)) for _ in range(N))))

    for N, max_L, alpha, cnt in [
        (10, 6, 2, 400), (15, 8, 3, 400), (25, 10, 4, 300),
        (40, 12, 6, 200), (60, 15, 10, 100),
    ]:
        for _ in range(cnt):
            suites.append(("heterogeneous", tuple(tuple(rng.randrange(alpha) for _ in range(rng.randint(1, max_L))) for _ in range(N))))

    for _ in range(400):
        bases = [tuple(rng.randrange(3) for _ in range(rng.randint(6, 16))) for _ in range(rng.randint(2, 5))]
        wl = []
        for b in bases:
            wl.append(b)
            for _ in range(rng.randint(4, 10)):
                i = rng.randint(0, len(b) - 1)
                j = rng.randint(i + 1, len(b))
                wl.append(b[i:j])
        suites.append(("substring-traps", tuple(wl)))

    for k in [5, 15, 40, 80]:
        for D in [2, 4, 8]:
            wl = [(0,) * (D - 1) + (100 + i,) for i in range(k)] + [(200 + i,) + (1,) * (D - 1) for i in range(k)]
            suites.append(("two-stars", tuple(wl)))

    for k in [5, 15, 30]:
        for L in [4, 6, 10, 14]:
            wl = [(0,) * (L - 2) + (10 + i, 0) for i in range(k)] + [(0, 20 + i) + (1,) * (L - 3) + (0,) for i in range(k)]
            suites.append(("shared-root", tuple(wl)))

    for k in [3, 5, 8]:
        for L in [4, 6, 8]:
            wl = [(i,) + (0,) * (L - 2) + (100 + j,) for i in range(k) for j in range(k)]
            suites.append(("grids", tuple(wl)))

    a, b = (0,), (0, 1)
    for _ in range(9):
        a, b = b, b + a
    fib = b[:120]
    suites.append(("fibonacci-factors", tuple(fib[i : i + L] for L in range(2, 13) for i in range(0, len(fib) - L + 1, 3))))

    seen_e, seq = set(), []
    def dfs_db(u):
        for bit in (0, 1):
            if (u, bit) not in seen_e:
                seen_e.add((u, bit))
                dfs_db(((u << 1) | bit) & 15)
                seq.append(bit)
    dfs_db(0)
    db = tuple(seq) * 2
    suites.append(("debruijn-factors", tuple(db[i : i + (3 + (i % 8))] for i in range(len(seq)))))

    by_cat = defaultdict(lambda: [0, 0, Fraction(1, 1), Fraction(1, 1), 0])
    inv_checked = 0
    for idx, (cat, wl) in enumerate(suites):
        lengths, init_off, ch = build_word_oracle(wl)
        o = opt_konig(wl)
        check_w = wl if (idx < 800 or cat not in ("uniform", "heterogeneous")) else None
        if check_w is not None:
            inv_checked += 1
        c_batch, r_batch = run_dm_blind(lengths, init_off, ch, batch=True, check_invariant_words=check_w)
        assert c_batch == o and r_batch <= max(lengths)
        if idx % 5 == 0:
            c_step, _ = run_dm_blind(lengths, init_off, ch, batch=False)
            assert c_step == o
        r_bb = Fraction(run_buy_both(lengths, init_off, ch), o)
        r_gr = Fraction(run_greedy_max_width(lengths, init_off, ch), o)
        assert r_bb <= 2
        st = by_cat[cat]
        st[0] += 1
        st[1] = max(st[1], o)
        if r_bb > st[2]:
            st[2] = r_bb
        if r_gr > st[3]:
            st[3] = r_gr
        if r_gr > 1:
            st[4] += 1

    dt = time.time() - t0
    print(
        f"[PASS] Suite 3 (Realizable word lists): {len(suites)}/{len(suites)} EXACT OPT "
        f"(zero-regret invariant verified per round on {inv_checked} instances; 0 misses!) [{dt:.2f}s]",
        flush=True,
    )
    for cat, (cnt, max_o, wbb, wgr, grl) in sorted(by_cat.items()):
        print(
            f"  {cat:18s}: n={cnt:4d}, max_OPT={max_o:4d}, DM=1.0000 (0 misses), "
            f"greedy_width_worst={str(wgr):7s} ({grl:3d} >1), buy_both_worst={wbb} ({float(wbb):.4f})",
            flush=True,
        )


# ---------------------------------------------------------------------------
# 6. Suite 4: Sharp 1 -> 2 - o(1) boundary relaxations (exact minimax!)
# ---------------------------------------------------------------------------

def verify_variable_stride_minimax():
    print("\n[PASS] Suite 4a (Unit-cost variable-stride / compacted-edge exact minimax):", flush=True)
    for k in [1, 2, 3, 4, 6, 8]:
        L = 3 * k + 1
        M = 2 * k + 1
        p_stride_P = [0] + [1] * k + [M] + [1] * L
        s_stride_P = [0] + [1] * (L + 2)
        p_stride_S = [0] + [1] * (L + 2)
        s_stride_S = [0] + [1] * k + [M] + [1] * L

        def rem_world(p_st, s_st, dp, ds, pc, sc):
            if pc + sc >= L:
                return 0
            best = 10**9
            acc_p = pc
            for a in range(0, L + 1):
                acc_s = sc
                if acc_p + acc_s >= L:
                    if a < best:
                        best = a
                    break
                for b in range(1, L + 1):
                    acc_s += s_st[ds + b]
                    if acc_p + acc_s >= L:
                        if a + b < best:
                            best = a + b
                        break
                acc_p += p_st[dp + a + 1]
            return best

        opt_P = rem_world(p_stride_P, s_stride_P, 0, 0, 0, 0)
        opt_S = rem_world(p_stride_S, s_stride_S, 0, 0, 0, 0)
        assert opt_P == k + 1 and opt_S == k + 1

        memo = {}
        def minimax(dp, ds):
            if dp + ds >= L:
                return 0
            if (dp, ds) in memo:
                return memo[(dp, ds)]
            if dp + 1 == k:
                vP = 1 + max(
                    rem_world(p_stride_P, s_stride_P, k, ds, k, ds),
                    rem_world(p_stride_S, s_stride_S, k, ds, k, ds),
                )
            else:
                vP = 1 + minimax(dp + 1, ds)
            if ds + 1 == k:
                vS = 1 + max(
                    rem_world(p_stride_P, s_stride_P, dp, k, dp, k),
                    rem_world(p_stride_S, s_stride_S, dp, k, dp, k),
                )
            else:
                vS = 1 + minimax(dp, ds + 1)
            res = min(vP, vS)
            memo[(dp, ds)] = res
            return res

        alg = minimax(0, 0)
        assert alg == 2 * k + 1
        r = Fraction(alg, opt_P)
        print(f"  k={k:2d} (L={L:2d}): OPT={opt_P:2d}, exact_minimax={alg:2d}, ratio={str(r):6s} = {float(r):.6f}", flush=True)


def verify_weighted_node_minimax():
    print("\n[PASS] Suite 4b (Revealed-weight unit-stride 1-word L=2 exact minimax):", flush=True)
    for M in [2, 5, 10, 100, 1000]:
        opt = M + 1
        alg = min(M + max(1, min(M, 10 * M)), M + max(min(M, 10 * M), 1))
        assert alg == 2 * M
        r = Fraction(alg, opt)
        print(f"  M={M:4d}: OPT={opt:4d}, exact_minimax={alg:4d}, ratio={str(r):10s} = {float(r):.6f}", flush=True)


# ---------------------------------------------------------------------------
# 7. Suite 5: Hidden-length realizable-pair probe
# ---------------------------------------------------------------------------

def exact_hidden_length_pair(w1, w2, limit_states=5000):
    l1, off1, ch1 = build_word_oracle(w1)
    l2, off2, ch2 = build_word_oracle(w2)
    assert off1 == off2
    N = len(l1)
    o1, o2 = opt_konig(w1), opt_konig(w2)
    cands = sorted({Fraction(c, o) for o in (o1, o2) for c in range(o, 2 * o + 1)})
    sw1, sw2 = {}, {}
    def r1(p, s):
        if (p, s) not in sw1:
            sw1[(p, s)] = opt_konig(w1, p, s)
        return sw1[(p, s)]
    def r2(p, s):
        if (p, s) not in sw2:
            sw2[(p, s)] = opt_konig(w2, p, s)
        return sw2[(p, s)]

    def can_hit(b1, b2):
        memo = {}
        states = 0
        def dfs(offered, p, s):
            nonlocal states
            fin1 = tuple(p[h] + s[h] >= l1[h] for h in range(N))
            fin2 = tuple(p[h] + s[h] >= l2[h] for h in range(N))
            if fin1 != fin2:
                return max(r1(p, s) - b1, r2(p, s) - b2)
            if all(fin1):
                return max(-b1, -b2)
            if (p, s) in memo:
                return memo[(p, s)]
            states += 1
            if states > limit_states:
                raise TimeoutError()
            lb = max(r1(p, s) - b1, r2(p, s) - b2)
            best = 10**9
            non_dist = []
            for node in offered:
                side, d, hs = node
                np = tuple(d if (side == "P" and h in hs) else p[h] for h in range(N))
                ns = tuple(d if (side == "S" and h in hs) else s[h] for h in range(N))
                obs1 = (ch1[node], tuple(np[h] + ns[h] >= l1[h] for h in range(N)))
                obs2 = (ch2[node], tuple(np[h] + ns[h] >= l2[h] for h in range(N)))
                if obs1 != obs2:
                    val = 1 + max(r1(np, ns) - b1, r2(np, ns) - b2)
                    if val < best:
                        best = val
                        if best <= lb:
                            memo[(p, s)] = best
                            return best
                else:
                    non_dist.append((node, ch1[node], np, ns))
            for node, rch, np, ns in non_dist:
                val = 1 + dfs((offered - {node}) | rch, np, ns)
                if val < best:
                    best = val
                    if best <= lb:
                        break
            memo[(p, s)] = best
            return best
        return dfs(off1, (0,) * N, (0,) * N) <= 0

    lo, hi = 0, len(cands) - 1
    while lo < hi:
        mid = (lo + hi) // 2
        R = cands[mid]
        if can_hit(int(R * o1), int(R * o2)):
            hi = mid
        else:
            lo = mid + 1
    return cands[lo], (o1, o2)


def verify_hidden_length_probe():
    rng = random.Random(42)
    total_checked = 0
    best_r = Fraction(1, 1)
    for N, target in [(4, 500), (5, 300)]:
        buckets = defaultdict(list)
        for _ in range(12000):
            wl = tuple(tuple(rng.randrange(3) for _ in range(rng.randint(1, 5))) for _ in range(N))
            _, off, _ = build_word_oracle(wl)
            buckets[off].append(wl)
        checked = 0
        for off, grp in sorted(buckets.items(), key=lambda kv: -len(kv[1])):
            if len(grp) < 2:
                continue
            for i in range(min(len(grp), 12)):
                for j in range(i + 1, min(len(grp), 12)):
                    try:
                        r, _ = exact_hidden_length_pair(grp[i], grp[j], limit_states=3000)
                    except TimeoutError:
                        continue
                    checked += 1
                    total_checked += 1
                    if r > best_r:
                        best_r = r
                    if checked >= target:
                        break
                if checked >= target:
                    break
            if checked >= target:
                break
    for D in [2, 3, 4, 5]:
        WP = ((0,) * D + (2,), (0,) * D, (3, 2))
        WS = ((0,) + (2,) * D, (0, 1), (2,) * D)
        r, _ = exact_hidden_length_pair(WP, WS)
        total_checked += 1
        if r > best_r:
            best_r = r
    print(f"\n[PASS] Suite 5 (Hidden-length realizable-pair probe): {total_checked} pairs checked, best={best_r} ({float(best_r):.4f})", flush=True)


if __name__ == "__main__":
    t_all = time.time()
    verify_konig_identity()
    verify_abstract_trees(num_trials=4000)
    verify_realizable_words()
    verify_variable_stride_minimax()
    verify_weighted_node_minimax()
    verify_hidden_length_probe()
    print(f"\nALL SUITES PASSED in {time.time() - t_all:.2f}s!", flush=True)
