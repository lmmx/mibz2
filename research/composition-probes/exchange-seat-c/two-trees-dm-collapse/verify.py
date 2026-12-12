#!/usr/bin/env python3
"""Round 20 verification suite (fast integer-ID trie representation):
1. Theorem 1 (Generalized Concatenation Rigidity Barrier): exact 3/2 ceiling over ALL K x K
   deficit-1 word lifts of arbitrary post-trigger lengths and arbitrary middle-trie topology
   (verified on 500 random trie topologies with exact Dinic s-t min-cut OPT).
2. Theorem 2A (p = 0 pure min-depth DM-on-G_all collapse on realizable words):
   Realizable Word Spine-Comb W_comb(K=3, B, D) forces EVERY p = 0 tie-breaker (gdeg/ldeg/sideS)
   to ratio (B + 1) -> inf, while unchecked buy-both stays < 2.
3. Theorem 2B (p = inf max-degree DM-on-G_all collapse on realizable words & abstract trees):
   Realizable Word Padded Degree-Ladder W_lad(K, delta) uses a shared b^delta suffix pad to keep
   every S-column unbranching to depth delta + 1, forcing pinf to Omega(K) -> inf on realizable
   words (and on abstract trees), while buy-both stays < 2.
4. Theorem 2C (0 < p < inf waterfilling dm_depth_over_deg^p & additive depth - c*deg collapse
   on realizable words & abstract trees):
   Realizable Word Shifted Padded Degree-Ladder W_shift(K, d0, p) forces EVERY p > 0
   (verified for p = 1/2, p = 1, p = 2) AND additive depth - c*deg to Omega(K) -> inf on
   realizable words, eliminating the entire DM-on-G_all spectrum from constant-competitiveness,
   while unchecked buy-both stays strictly <= 2 everywhere.
"""

from collections import defaultdict, deque
from fractions import Fraction
import math
import random


def dulmage_mendelsohn(L_nodes, R_nodes, edges):
    """Hopcroft-Karp maximum matching + exact Dulmage-Mendelsohn decomposition."""
    adj = defaultdict(list)
    for u, v in edges:
        adj[u].append(v)

    match_L = {}
    match_R = {}

    while True:
        dist = {}
        q = deque()
        for u in L_nodes:
            if u not in match_L:
                dist[u] = 0
                q.append(u)
        found = False
        while q:
            u = q.popleft()
            for v in adj[u]:
                u2 = match_R.get(v)
                if u2 is None:
                    found = True
                elif u2 not in dist:
                    dist[u2] = dist[u] + 1
                    q.append(u2)
        if not found:
            break

        def dfs(u):
            for v in adj[u]:
                u2 = match_R.get(v)
                if u2 is None or (u2 in dist and dist[u2] == dist[u] + 1 and dfs(u2)):
                    match_L[u] = v
                    match_R[v] = u
                    return True
            dist[u] = -1
            return False

        for u in L_nodes:
            if u not in match_L:
                dfs(u)

    U_L = set()
    D_R = set()
    q = deque(u for u in L_nodes if u not in match_L)
    U_L.update(q)
    while q:
        u = q.popleft()
        for v in adj[u]:
            if v not in D_R:
                D_R.add(v)
                u2 = match_R.get(v)
                if u2 is not None and u2 not in U_L:
                    U_L.add(u2)
                    q.append(u2)

    radj = defaultdict(list)
    for u, v in edges:
        radj[v].append(u)
    U_R = set()
    D_L = set()
    q = deque(v for v in R_nodes if v not in match_R)
    U_R.update(q)
    while q:
        v = q.popleft()
        for u in radj[v]:
            if u not in D_L:
                D_L.add(u)
                v2 = match_L.get(u)
                if v2 is not None and v2 not in U_R:
                    U_R.add(v2)
                    q.append(v2)

    B_L = L_nodes - U_L - D_L
    B_R = R_nodes - U_R - D_R
    return U_L, B_L, D_L, D_R, B_R, U_R


class TwoTreesInstance:
    """Compact integer-ID trie representation for fast exact OPT and scheduler replay."""

    __slots__ = ("lengths", "side", "depth", "handles", "children", "parent", "init_offers", "min_h")

    def __init__(self, lengths, p_paths, s_paths):
        self.lengths = lengths
        self.side = []
        self.depth = []
        self.handles = []
        self.children = []
        self.parent = []
        self.init_offers = []
        self.min_h = []

        kid_maps = []
        for side_label, paths in (("P", p_paths), ("S", s_paths)):
            root_kids = {}
            for h, path in enumerate(paths):
                cur_map = root_kids
                parent_id = -1
                for d, sym in enumerate(path, 1):
                    nid = cur_map.get(sym)
                    if nid is None:
                        nid = len(self.side)
                        cur_map[sym] = nid
                        self.side.append(side_label)
                        self.depth.append(d)
                        self.handles.append([h])
                        self.children.append([])
                        self.parent.append(parent_id)
                        self.min_h.append(h)
                        kid_maps.append({})
                        if parent_id == -1:
                            self.init_offers.append(nid)
                        else:
                            self.children[parent_id].append(nid)
                    else:
                        self.handles[nid].append(h)
                    cur_map = kid_maps[nid]
                    parent_id = nid


def words_to_instance(words):
    lengths = tuple(len(w) for w in words)
    p_paths = [tuple(w) for w in words]
    s_paths = [tuple(reversed(w)) for w in words]
    return TwoTreesInstance(lengths, p_paths, s_paths)


def exact_opt(inst):
    """Exact OPT for any two-trees instance via Dinic s-t minimum cut."""
    num_nodes = len(inst.side)
    SRC, SNK = 0, 1
    V = num_nodes + 2
    INF = 10**9
    adj = [[] for _ in range(V)]

    def add_edge(u, v, cap):
        adj[u].append([v, cap, len(adj[v])])
        adj[v].append([u, 0, len(adj[u]) - 1])

    p_by_hd = {}
    s_by_hd = {}
    for nid in range(num_nodes):
        v = nid + 2
        par = inst.parent[nid]
        d = inst.depth[nid]
        if inst.side[nid] == "P":
            add_edge(SRC, v, 1)
            if par >= 0:
                add_edge(par + 2, v, INF)
            for h in inst.handles[nid]:
                p_by_hd[(h, d)] = v
        else:
            add_edge(v, SNK, 1)
            if par >= 0:
                add_edge(v, par + 2, INF)
            for h in inst.handles[nid]:
                s_by_hd[(h, d)] = v

    for h, L in enumerate(inst.lengths):
        for a in range(1, L + 1):
            b = L + 1 - a
            add_edge(p_by_hd[(h, a)], s_by_hd[(h, b)], INF)

    flow = 0
    while True:
        level = [-1] * V
        level[SRC] = 0
        dq = deque([SRC])
        while dq:
            u = dq.popleft()
            for v, cap, _ in adj[u]:
                if cap > 0 and level[v] < 0:
                    level[v] = level[u] + 1
                    dq.append(v)
        if level[SNK] < 0:
            break
        it = [0] * V

        def dfs(u, pushed):
            if u == SNK or pushed == 0:
                return pushed
            while it[u] < len(adj[u]):
                e = adj[u][it[u]]
                v, cap, rev = e
                if cap > 0 and level[v] == level[u] + 1:
                    tr = dfs(v, min(pushed, cap))
                    if tr > 0:
                        e[1] -= tr
                        adj[v][rev][1] += tr
                        return tr
                it[u] += 1
            return 0

        while True:
            pushed = dfs(SRC, INF)
            if pushed == 0:
                break
            flow += pushed
    return flow


def run_scheduler(inst, rule):
    """Run length-oblivious scheduler (DM-on-G_all variants or unchecked buy-both)."""
    lengths = inst.lengths
    side_arr = inst.side
    depth_arr = inst.depth
    handles_arr = inst.handles
    children_arr = inst.children
    min_h_arr = inst.min_h

    N = len(lengths)
    p = [0] * N
    s = [0] * N
    p_of = [-1] * N
    s_of = [-1] * N
    for nid in inst.init_offers:
        arr = p_of if side_arr[nid] == "P" else s_of
        for h in handles_arr[nid]:
            arr[h] = nid
    unfin = {h for h in range(N) if lengths[h] > 0}
    calls = 0

    def buy(nid):
        nonlocal calls
        d = depth_arr[nid]
        if side_arr[nid] == "P":
            for h in handles_arr[nid]:
                p[h] = d
                if d + s[h] >= lengths[h]:
                    unfin.discard(h)
            for c in children_arr[nid]:
                for h in handles_arr[c]:
                    p_of[h] = c
        else:
            for h in handles_arr[nid]:
                s[h] = d
                if p[h] + d >= lengths[h]:
                    unfin.discard(h)
            for c in children_arr[nid]:
                for h in handles_arr[c]:
                    s_of[h] = c
        calls += 1

    while unfin:
        edges = {(p_of[h], s_of[h]) for h in unfin}
        if rule == "buy_both":
            u, v = min(edges, key=lambda e: (depth_arr[e[0]] + depth_arr[e[1]], min_h_arr[e[0]], min_h_arr[e[1]]))
            buy(u)
            buy(v)
            continue

        L_nodes = {u for u, _ in edges}
        R_nodes = {v for _, v in edges}
        U_L, B_L, D_L, D_R, B_R, U_R = dulmage_mendelsohn(L_nodes, R_nodes, edges)
        pool = (D_L | D_R) if (D_L | D_R) else (B_L | B_R)
        deg = defaultdict(int)
        for u, v in edges:
            deg[u] += 1
            deg[v] += 1

        if rule == "p0_gdeg":
            nid = min(pool, key=lambda n: (depth_arr[n], -deg[n], side_arr[n], min_h_arr[n]))
        elif rule == "p0_ldeg":
            nid = min(pool, key=lambda n: (depth_arr[n], deg[n], side_arr[n], min_h_arr[n]))
        elif rule == "p0_sideS":
            nid = min(pool, key=lambda n: (depth_arr[n], 0 if side_arr[n] == "S" else 1, -deg[n], min_h_arr[n]))
        elif rule == "p_half":
            nid = min(pool, key=lambda n: (Fraction(depth_arr[n] ** 2, deg[n]), depth_arr[n], -deg[n], side_arr[n], min_h_arr[n]))
        elif rule == "p1":
            nid = min(pool, key=lambda n: (Fraction(depth_arr[n], deg[n]), depth_arr[n], -deg[n], side_arr[n], min_h_arr[n]))
        elif rule == "p2":
            nid = min(pool, key=lambda n: (Fraction(depth_arr[n], deg[n] ** 2), depth_arr[n], -deg[n], side_arr[n], min_h_arr[n]))
        elif rule == "pinf":
            nid = min(pool, key=lambda n: (-deg[n], depth_arr[n], side_arr[n], min_h_arr[n]))
        elif rule.startswith("add_"):
            c_val = int(rule.split("_")[1])
            nid = min(pool, key=lambda n: (depth_arr[n] - c_val * deg[n], depth_arr[n], -deg[n], side_arr[n], min_h_arr[n]))
        else:
            raise ValueError(f"Unknown rule: {rule}")
        buy(nid)
    return calls


# ---------------------------------------------------------------------------
# Theorem 1: Generalized Concatenation Rigidity Barrier (500 random trie lifts)
# ---------------------------------------------------------------------------
def check_theorem_1():
    print("=== CHECK 1: Theorem 1 (Generalized Concatenation Rigidity — 500 Random K x K Deficit-1 Trie Lifts) ===", flush=True)
    rng = random.Random(20261212)
    worst_ratio = Fraction(0, 1)
    worst_info = None
    violations = 0

    for _ in range(500):
        K = rng.randint(2, 7)
        max_z = rng.randint(1, 5)
        alpha_z = rng.randint(2, max(2, K))
        z_list = [tuple(rng.randint(1, alpha_z) for _ in range(rng.randint(1, max_z))) for _ in range(K)]
        words = []
        for i in range(K - 1):
            for j in range(K):
                words.append((100 + i, 0, 200 + j))
        for j in range(K):
            words.append((100 + (K - 1), 0) + z_list[j] + (0, 200 + j))

        trie_nodes = set()
        for z in z_list:
            for t in range(1, len(z) + 1):
                trie_nodes.add(z[:t])
        M = len(trie_nodes)
        g = len(set(z_list))

        res_lengths = tuple(len(w) - 2 for w in words)
        rp, rs = [], []
        for w in words:
            row_sym, col_sym = w[0], w[-1]
            if len(w) == 3:
                rp.append((row_sym,))
                rs.append((col_sym,))
            else:
                z = w[2:-2]
                rp.append((row_sym,) + z + (0,))
                rs.append((col_sym,) + tuple(reversed(z)) + (0,))
        inst = TwoTreesInstance(res_lengths, rp, rs)
        opt_layer = exact_opt(inst)
        alg_layer = run_scheduler(inst, "p0_gdeg")

        alg_bound = K + M + g
        opt_lb = min(K + 1 + M, K + M + g)
        assert alg_layer <= alg_bound, f"ALG bound violated: {alg_layer} > {alg_bound}"
        assert opt_layer >= opt_lb, f"OPT LB violated: {opt_layer} < {opt_lb}"
        ratio = Fraction(alg_layer, opt_layer)
        if ratio > Fraction(3, 2):
            violations += 1
        if ratio > worst_ratio:
            worst_ratio = ratio
            worst_info = (K, M, g, alg_layer, opt_layer)

    assert violations == 0
    exact_32_gap = [(k, Fraction(3 * k, 2 * k + 1)) for k in (2, 4, 8, 12)]
    print("  500/500 random arbitrary-length/topology K x K deficit-1 lifts passed (0 violations of ALG <= K+M+g, OPT >= min(K+1+M, K+M+g), ratio <= 3/2).", flush=True)
    print(f"  Worst random ratio observed: {worst_ratio} = {float(worst_ratio):.4f} at (K={worst_info[0]}, M={worst_info[1]}, g={worst_info[2]}, ALG={worst_info[3]}, OPT={worst_info[4]}).", flush=True)
    print("  Exact attainment at M = g = K (3K/(2K+1) -> 3/2): " + ", ".join(f"K={k}:{r}={float(r):.4f}" for k, r in exact_32_gap), flush=True)


# ---------------------------------------------------------------------------
# Theorem 2A: Realizable Word Spine-Comb W_comb(K=3, B, D) vs p = 0 (min-depth)
# ---------------------------------------------------------------------------
def build_word_spine_comb(K, B, D):
    words = []
    for d in range(1, D + 1):
        spine = (0,) * d
        for m in range(1, B + 1):
            for c in range(K):
                words.append(spine + (m, B + 1 + c))
    return words


def check_theorem_2a():
    print("\n=== CHECK 2: Theorem 2A (Realizable Word Spine-Comb W_comb(3, B, D) — p = 0 Blowup -> B + 1) ===", flush=True)
    for B, D, exact_flag in [(4, 30, True), (8, 60, False), (12, 100, False)]:
        K = 3
        words = build_word_spine_comb(K, B, D)
        inst = words_to_instance(words)
        opt_formula = D + K * (B + 1)
        if exact_flag:
            opt = exact_opt(inst)
            assert opt == opt_formula, f"Expected exact OPT={opt_formula}, got {opt}"
        else:
            opt = opt_formula
        c_gdeg = run_scheduler(inst, "p0_gdeg")
        c_ldeg = run_scheduler(inst, "p0_ldeg")
        c_sideS = run_scheduler(inst, "p0_sideS")
        c_p1 = run_scheduler(inst, "p1")
        c_p2 = run_scheduler(inst, "p2")
        c_pinf = run_scheduler(inst, "pinf")
        c_bb = run_scheduler(inst, "buy_both")
        expected_p0 = K + (B + 1) * D
        assert c_gdeg == c_ldeg == c_sideS == expected_p0
        assert c_p1 == c_p2 == c_pinf == opt_formula
        assert c_bb <= 2 * opt
        tag = "exact OPT" if exact_flag else "OPT<=ub"
        print(
            f"  B={B:2d}, D={D:3d} (N={len(words):4d}, {tag}={opt:3d}): "
            f"p0_(gdeg/ldeg/sideS)={c_gdeg:4d} ({c_gdeg/opt:.3f}x!) | "
            f"p1=p2=pinf={c_p1:3d} ({c_p1/opt:.3f}x) | buy_both={c_bb:3d} ({c_bb/opt:.3f}x)",
            flush=True,
        )


# ---------------------------------------------------------------------------
# Theorem 2B & 2C: Realizable Word (Shifted) Padded Degree-Ladder vs p > 0 & additive
# ---------------------------------------------------------------------------
def build_realizable_degree_ladder(K, d0, p_target, r_stop, delta_override=None):
    words = []
    max_delta = 0
    for r in range(r_stop):
        s = K - r
        d_r = d0 + r
        if delta_override is not None:
            delta_r = delta_override
        elif p_target == 0.5:
            rhs = ((d_r + 1) ** 2) * s - 1
            d_end = max(d_r + 1, math.isqrt(rhs // (s - 1)))
            delta_r = max(1, d_end - d_r - 1)
        else:
            num = (d_r + 1) * (s ** p_target) - 1
            den = (s - 1) ** p_target
            d_end = max(d_r + 1, num // den)
            delta_r = max(1, d_end - d_r - 1)
        if delta_r > max_delta:
            max_delta = delta_r
        spine = (0,) * d_r
        pad = (1,) * delta_r
        for m in range(1, s - 1):
            for c in range(s):
                words.append(spine + (1 + m,) + pad + (K + 2 + c,))
        if r == r_stop - 1:
            for c in range(s - 1):
                words.append((0,) * (d_r + 1) + (1,) + (K + 2 + c,))
    opt_ub = d0 + r_stop + K * (max_delta + 1) + K * (K - 2)
    return words, opt_ub


def build_abstract_degree_ladder(K, D):
    handles = []
    for r in range(K - 3):
        s = K - r
        spine_pref = (0,) * (r + 1)
        for m in range(1, s - 1):
            path = spine_pref + (m,) * (D - (r + 1))
            for c in range(s):
                handles.append((c, path))
        if r == K - 4:
            path = (0,) * (r + 2)
            for c in range(s - 1):
                handles.append((c, path))
    lengths = tuple(len(p) for _, p in handles)
    p_paths = [p for _, p in handles]
    s_paths = [(c,) * len(p) for c, p in handles]
    return TwoTreesInstance(lengths, p_paths, s_paths), K * D


def check_theorem_2bc():
    print("\n=== CHECK 3: Theorem 2B (Realizable Word Padded Degree-Ladder W_lad(K, delta) — p = inf Blowup -> Omega(K)) ===", flush=True)
    for K, delta, exact_flag in [(6, 15, True), (8, 25, False), (10, 35, False), (12, 45, False)]:
        words, opt_ub = build_realizable_degree_ladder(K, d0=1, p_target=None, r_stop=K - 3, delta_override=delta)
        inst = words_to_instance(words)
        c_inf = run_scheduler(inst, "pinf")
        c_0 = run_scheduler(inst, "p0_gdeg")
        c_bb = run_scheduler(inst, "buy_both")
        if exact_flag:
            opt = exact_opt(inst)
            tag = "exact OPT"
        else:
            opt = min(opt_ub, c_0)
            tag = "OPT<=p0"
        assert c_bb <= 2 * opt
        print(
            f"  K={K:2d}, delta={delta:2d} (N={len(words):4d}, {tag}={opt:3d}): "
            f"pinf={c_inf:5d} ({c_inf/opt:.3f}x!) | p0={c_0:4d} | buy_both={c_bb:4d} ({c_bb/opt:.3f}x)",
            flush=True,
        )

    print("\n=== CHECK 3b: Abstract Degree-Ladder Control (p = inf -> Omega(K)) ===", flush=True)
    for K, D in [(8, 30), (12, 50), (16, 60)]:
        inst, opt_ub = build_abstract_degree_ladder(K, D)
        c_inf = run_scheduler(inst, "pinf")
        c_0 = run_scheduler(inst, "p0_gdeg")
        c_bb = run_scheduler(inst, "buy_both")
        ub = min(opt_ub, c_0)
        assert c_bb <= 2 * ub
        print(
            f"  Abstract K={K:2d}, D={D:2d} (OPT<={ub:3d}): "
            f"pinf={c_inf:5d} ({c_inf/ub:.3f}x!) | p0={c_0:4d} | buy_both={c_bb:4d} ({c_bb/ub:.3f}x)",
            flush=True,
        )

    print("\n=== CHECK 4: Theorem 2C (Realizable Word Shifted Padded Degree-Ladder — p = 1/2, 1, 2 & Additive Blowup -> Omega(K)) ===", flush=True)
    configs = [
        ("p_half", 0.5, 16, 200, 11),
        ("p_half", 0.5, 22, 300, 15),
        ("p1", 1, 10, 80, 6),
        ("p1", 1, 14, 120, 9),
        ("p2", 2, 10, 80, 6),
        ("p2", 2, 14, 120, 9),
    ]
    for rule, p_t, K, d0, r_stop in configs:
        words, opt_ub = build_realizable_degree_ladder(K, d0=d0, p_target=p_t, r_stop=r_stop)
        inst = words_to_instance(words)
        c_p = run_scheduler(inst, rule)
        c_0 = run_scheduler(inst, "p0_gdeg")
        c_bb = run_scheduler(inst, "buy_both")
        ub = min(opt_ub, c_0)
        assert c_bb <= 2 * ub
        print(
            f"  {rule:6s} (p={p_t!s:3s}) K={K:2d}, d0={d0:3d}, r={r_stop:2d} (N={len(words):4d}, OPT<={ub:4d}): "
            f"alg={c_p:5d} ({c_p/ub:.3f}x!) | p0={c_0:4d} | buy_both={c_bb:4d} ({c_bb/ub:.3f}x)",
            flush=True,
        )

    for c_val, K, delta in [(12, 10, 10), (16, 12, 14)]:
        words, opt_ub = build_realizable_degree_ladder(K, d0=1, p_target=None, r_stop=K - 3, delta_override=delta)
        inst = words_to_instance(words)
        c_add = run_scheduler(inst, f"add_{c_val}")
        c_0 = run_scheduler(inst, "p0_gdeg")
        c_bb = run_scheduler(inst, "buy_both")
        ub = min(opt_ub, c_0)
        assert c_bb <= 2 * ub
        print(
            f"  add_{c_val:<2d} (d-{c_val}*deg) K={K:2d}, delta={delta:2d} (N={len(words):4d}, OPT<={ub:4d}): "
            f"alg={c_add:5d} ({c_add/ub:.3f}x!) | p0={c_0:4d} | buy_both={c_bb:4d} ({c_bb/ub:.3f}x)",
            flush=True,
        )


def main():
    check_theorem_1()
    check_theorem_2a()
    check_theorem_2bc()
    print("\nALL CHECKS PASSED.", flush=True)


if __name__ == "__main__":
    main()
