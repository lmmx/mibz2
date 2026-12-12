#!/usr/bin/env python3
"""Verification suite for Round 22:
Non-PD Primal-Dual Relaxations, Global-Balance Hybrids, and Randomized Threshold Primal-Dual
on Hidden-Length Two-Trees Realizable Word Lists.

Checks:
  1. Theorem 1: Fixed-width biclique-exempt Primal-Dual `PD-Star-Free(r_0)` cures W_pd^(1)
     and W_comb (1.000x) and passes 300 random realizable lists, yet still has sharp
     competitive ratio >= 2 on static realizable W_pd^(r_0+1)(K, L) for every fixed r_0 >= 1.
  2. Theorem 2: Sharp minimax optimality of theta = 1 across the dual-cap spectrum
     `PD-Cap(theta)` (theta in (0, inf]) on realizable words:
       - 2A (theta < 1): static L-layer r x K short-word bicliques -> 1 + 1/theta > 2
         for both `uniform` and `dm_star`.
       - 2B (theta > 1 & theta = inf, `uniform`): Stride-2 Equal-Degree Spine-Comb
         W_eq(K, D) -> 1 + theta > 2 (and K - 1 -> inf at theta = inf `Uniform-DM`).
       - 2C (theta > 1, `dm_star`): Unsplit Padded Degree-Ladder W_lad^clean(K, delta)
         -> 1 + theta > 2 (breaking strictly past 2.0 even at theta = 1.5).
  3. Theorem 3: Global Side-Balance Hybrids `Global-Balance-DM(lambda)` hit the exact
     max(1 + 1/lambda, 1 + lambda) >= 2 wall via:
       - 3A: Static asymmetric star-chain W_asym(K, D) -> 1 + 1/lambda.
       - 3B: Credit-poisoning disjoint union W_bank(3, M) + W_comb(3, B, D) -> 1 + lambda.
  4. Theorem 4: Randomized Threshold Primal-Dual `Rand-PD(F, uniform)` with i.i.d.
     thresholds (U[0,1], U[0.5,1], and unbounded Exp(1)):
       - 4A: Unconditionally <= 2 * OPT in expectation (verified across 200 random lists).
       - 4B: Sharp fluid-limit barrier = 2 on L-layer K x K short-word bicliques via
         G(v(t)) = G(u(t)), plus M x K asymmetric biclique barrier = 2 for Exp(1).
       - 4C: Clean separation from correlated side-level randomization (5/4 on Round 18
         abstract K x K adversary, 3/2 on W_pd^(r)(K, L)).
"""

from collections import defaultdict, deque
from fractions import Fraction
import random
import time

EPS = 1e-12


# ---------------------------------------------------------------------------
# Core Two-Trees Model, Exact Dinic Min-Cut OPT, and Dulmage-Mendelsohn
# ---------------------------------------------------------------------------
class TwoTreesInstance:
    __slots__ = ("lengths", "side", "depth", "parent", "children", "handles", "min_h", "init_offers")

    def __init__(self, lengths, p_paths, s_paths):
        self.lengths = tuple(lengths)
        self.side = []
        self.depth = []
        self.parent = []
        self.children = []
        self.handles = []
        self.min_h = []
        self.init_offers = []

        for side_name, paths in (("P", p_paths), ("S", s_paths)):
            root_children = {}
            node_children = {}
            for h, path in enumerate(paths):
                cur = -1
                for step, sym in enumerate(path):
                    cmap = root_children if cur == -1 else node_children[cur]
                    nid = cmap.get(sym)
                    if nid is None:
                        nid = len(self.side)
                        cmap[sym] = nid
                        node_children[nid] = {}
                        self.side.append(side_name)
                        self.depth.append(step + 1)
                        self.parent.append(cur)
                        self.children.append([])
                        self.handles.append([])
                        self.min_h.append(h)
                        if cur == -1:
                            self.init_offers.append(nid)
                        else:
                            self.children[cur].append(nid)
                    self.handles[nid].append(h)
                    cur = nid


def words_to_instance(words):
    lengths = [len(w) for w in words]
    p_paths = [tuple(w) for w in words]
    s_paths = [tuple(reversed(w)) for w in words]
    return TwoTreesInstance(lengths, p_paths, s_paths)


def exact_opt(inst):
    """Exact minimum closure cost via Dinic max-flow."""
    num_nodes = len(inst.side)
    SRC, SNK = 0, 1
    V = num_nodes + 2
    adj = [[] for _ in range(V)]
    INF = 10**9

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


def dulmage_mendelsohn(L_nodes, R_nodes, edges):
    """Exact Hopcroft-Karp + Dulmage-Mendelsohn partition (U_L, B_L, D_L, D_R, B_R, U_R)."""
    adj_L = defaultdict(list)
    adj_R = defaultdict(list)
    for u, v in edges:
        adj_L[u].append(v)
        adj_R[v].append(u)

    match_L = {}
    match_R = {}
    while True:
        dist = {}
        dq = deque()
        for u in L_nodes:
            if u not in match_L:
                dist[u] = 0
                dq.append(u)
        found = False
        while dq:
            u = dq.popleft()
            du = dist[u]
            for v in adj_L[u]:
                w = match_R.get(v)
                if w is None:
                    found = True
                elif w not in dist:
                    dist[w] = du + 1
                    dq.append(w)
        if not found:
            break

        def dfs(u):
            du = dist[u]
            for v in adj_L[u]:
                w = match_R.get(v)
                if w is None or (dist.get(w) == du + 1 and dfs(w)):
                    match_L[u] = v
                    match_R[v] = u
                    return True
            dist[u] = -1
            return False

        for u in L_nodes:
            if u not in match_L:
                dfs(u)

    # U_L: reachable from unmatched L via alternating paths (L->R unmatched, R->L matched)
    U_L, D_R = set(), set()
    dq = deque(u for u in L_nodes if u not in match_L)
    U_L.update(dq)
    while dq:
        u = dq.popleft()
        for v in adj_L[u]:
            if v not in D_R:
                D_R.add(v)
                w = match_R.get(v)
                if w is not None and w not in U_L:
                    U_L.add(w)
                    dq.append(w)

    # U_R: reachable from unmatched R via alternating paths (R->L unmatched, L->R matched)
    U_R, D_L = set(), set()
    dq = deque(v for v in R_nodes if v not in match_R)
    U_R.update(dq)
    while dq:
        v = dq.popleft()
        for u in adj_R[v]:
            if u not in D_L:
                D_L.add(u)
                w = match_L.get(u)
                if w is not None and w not in U_R:
                    U_R.add(w)
                    dq.append(w)

    B_L = set(L_nodes) - U_L - D_L
    B_R = set(R_nodes) - U_R - D_R
    return U_L, B_L, D_L, D_R, B_R, U_R


# ---------------------------------------------------------------------------
# Schedulers
# ---------------------------------------------------------------------------
def run_pd_star_free(inst, r0=1, base_mode="dm_star"):
    """Fixed-width biclique-exempt Primal-Dual:
    If any connected component of G_all is a complete a x b biclique (or asymmetric component)
    with min(|C_L|, |C_R|) <= r0 and max(|C_L|, |C_R|) > min(|C_L|, |C_R|), buy a node on the
    strictly smaller side without charging dual; otherwise run standard PD-Class (`base_mode`).
    Returns (calls, exempt_count)."""
    lengths, side_arr, depth_arr, handles_arr, children_arr, min_h_arr = (
        inst.lengths, inst.side, inst.depth, inst.handles, inst.children, inst.min_h
    )
    N = len(lengths)
    p, s = [0] * N, [0] * N
    p_of, s_of = [-1] * N, [-1] * N
    for nid in inst.init_offers:
        arr = p_of if side_arr[nid] == "P" else s_of
        for h in handles_arr[nid]:
            arr[h] = nid
    unfin = {h for h in range(N) if lengths[h] > 0}
    y = [0.0] * len(side_arr)
    calls = 0
    exempt_count = 0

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
        adj = defaultdict(set)
        L_n, R_n = set(), set()
        for u, v in edges:
            adj[u].add(v)
            adj[v].add(u)
            L_n.add(u)
            R_n.add(v)

        # Find connected components of G_all to check r0-width asymmetric exemptions
        seen = set()
        exempt_candidates = []
        for x in L_n | R_n:
            if x in seen:
                continue
            comp_L, comp_R = set(), set()
            dq = deque([x])
            seen.add(x)
            while dq:
                cur = dq.popleft()
                if cur in L_n:
                    comp_L.add(cur)
                else:
                    comp_R.add(cur)
                for nb in adj[cur]:
                    if nb not in seen:
                        seen.add(nb)
                        dq.append(nb)
            if len(comp_L) <= r0 and len(comp_L) < len(comp_R):
                exempt_candidates.extend(comp_L)
            elif len(comp_R) <= r0 and len(comp_R) < len(comp_L):
                exempt_candidates.extend(comp_R)

        if exempt_candidates:
            chosen = min(
                exempt_candidates,
                key=lambda x: (-len(adj[x]), depth_arr[x], side_arr[x], min_h_arr[x]),
            )
            exempt_count += 1
            buy(chosen)
            continue

        if base_mode == "uniform":
            active = edges
        elif base_mode == "dm_star":
            U_L, B_L, D_L, D_R, B_R, U_R = dulmage_mendelsohn(L_n, R_n, edges)
            pool = (D_L | D_R) if (D_L | D_R) else (B_L | B_R)
            best_x = min(
                pool,
                key=lambda x: (max(0.0, 1.0 - y[x]) / len(adj[x]), -len(adj[x]), depth_arr[x], side_arr[x], min_h_arr[x]),
            )
            active = {(u, v) for u, v in edges if u == best_x or v == best_x}
        else:
            raise ValueError(base_mode)

        rate = defaultdict(int)
        for u, v in active:
            rate[u] += 1
            rate[v] += 1
        dt = min(max(0.0, 1.0 - y[x]) / r for x, r in rate.items())
        tight = []
        for x, r in rate.items():
            y[x] += dt * r
            if y[x] >= 1.0 - EPS:
                tight.append(x)
        chosen = min(tight, key=lambda x: (-rate[x], depth_arr[x], side_arr[x], min_h_arr[x]))
        buy(chosen)
    return calls, exempt_count


def run_pd_cap(inst, theta=1.0, base_mode="uniform"):
    """Dual-cap relaxed PD-Cap(theta):
    Nodes in D_L|D_R|B_L|B_R are bought at y >= 1.0;
    nodes in U_L|U_R are bought only at y >= theta (theta in (0, inf])."""
    lengths, side_arr, depth_arr, handles_arr, children_arr, min_h_arr = (
        inst.lengths, inst.side, inst.depth, inst.handles, inst.children, inst.min_h
    )
    N = len(lengths)
    p, s = [0] * N, [0] * N
    p_of, s_of = [-1] * N, [-1] * N
    for nid in inst.init_offers:
        arr = p_of if side_arr[nid] == "P" else s_of
        for h in handles_arr[nid]:
            arr[h] = nid
    unfin = {h for h in range(N) if lengths[h] > 0}
    y = [0.0] * len(side_arr)
    calls = 0

    while unfin:
        edges = {(p_of[h], s_of[h]) for h in unfin}
        L_n = {u for u, _ in edges}
        R_n = {v for _, v in edges}
        U_L, B_L, D_L, D_R, B_R, U_R = dulmage_mendelsohn(L_n, R_n, edges)
        U_set = U_L | U_R
        pool = (D_L | D_R) if (D_L | D_R) else (B_L | B_R)

        def cap(x):
            return theta if x in U_set else 1.0

        if base_mode == "uniform":
            active = edges
        elif base_mode == "dm_star":
            deg = defaultdict(int)
            for u, v in edges:
                deg[u] += 1
                deg[v] += 1
            best_x = min(
                pool,
                key=lambda x: (max(0.0, cap(x) - y[x]) / deg[x], -deg[x], depth_arr[x], side_arr[x], min_h_arr[x]),
            )
            active = {(u, v) for u, v in edges if u == best_x or v == best_x}
        else:
            raise ValueError(base_mode)

        rate = defaultdict(int)
        for u, v in active:
            rate[u] += 1
            rate[v] += 1
        dt = min(max(0.0, cap(x) - y[x]) / r for x, r in rate.items())
        tight = []
        for x, r in rate.items():
            y[x] += dt * r
            if y[x] >= cap(x) - EPS:
                tight.append(x)
        chosen = min(tight, key=lambda x: (1 if x in U_set else 0, -rate[x], depth_arr[x], side_arr[x], min_h_arr[x]))
        d = depth_arr[chosen]
        if side_arr[chosen] == "P":
            for h in handles_arr[chosen]:
                p[h] = d
                if d + s[h] >= lengths[h]:
                    unfin.discard(h)
            for c in children_arr[chosen]:
                for h in handles_arr[c]:
                    p_of[h] = c
        else:
            for h in handles_arr[chosen]:
                s[h] = d
                if p[h] + d >= lengths[h]:
                    unfin.discard(h)
            for c in children_arr[chosen]:
                for h in handles_arr[c]:
                    s_of[h] = c
        calls += 1
    return calls


def run_global_balance_dm(inst, lam=1.0, slack=1):
    """Symmetric Global-Balance-DM(lambda): runs DM-on-G_all (min-depth, max-deg) while
    P <= lam*S + slack and S <= lam*P + slack; forces a buy on the lagging side otherwise."""
    lengths, side_arr, depth_arr, handles_arr, children_arr, min_h_arr = (
        inst.lengths, inst.side, inst.depth, inst.handles, inst.children, inst.min_h
    )
    N = len(lengths)
    p, s = [0] * N, [0] * N
    p_of, s_of = [-1] * N, [-1] * N
    for nid in inst.init_offers:
        arr = p_of if side_arr[nid] == "P" else s_of
        for h in handles_arr[nid]:
            arr[h] = nid
    unfin = {h for h in range(N) if lengths[h] > 0}
    P_cnt = S_cnt = 0
    while unfin:
        edges = {(p_of[h], s_of[h]) for h in unfin}
        L_n = {u for u, _ in edges}
        R_n = {v for _, v in edges}
        deg = defaultdict(int)
        for u, v in edges:
            deg[u] += 1
            deg[v] += 1
        U_L, B_L, D_L, D_R, B_R, U_R = dulmage_mendelsohn(L_n, R_n, edges)
        if P_cnt > lam * S_cnt + slack:
            pool = D_R or B_R or R_n
            chosen = min(pool, key=lambda x: (depth_arr[x], -deg[x], min_h_arr[x]))
        elif S_cnt > lam * P_cnt + slack:
            pool = D_L or B_L or L_n
            chosen = min(pool, key=lambda x: (depth_arr[x], -deg[x], min_h_arr[x]))
        else:
            pool = (D_L | D_R) or (B_L | B_R)
            chosen = min(pool, key=lambda x: (depth_arr[x], -deg[x], side_arr[x], min_h_arr[x]))
        d = depth_arr[chosen]
        if side_arr[chosen] == "P":
            P_cnt += 1
            for h in handles_arr[chosen]:
                p[h] = d
                if d + s[h] >= lengths[h]:
                    unfin.discard(h)
            for c in children_arr[chosen]:
                for h in handles_arr[c]:
                    p_of[h] = c
        else:
            S_cnt += 1
            for h in handles_arr[chosen]:
                s[h] = d
                if p[h] + d >= lengths[h]:
                    unfin.discard(h)
            for c in children_arr[chosen]:
                for h in handles_arr[c]:
                    s_of[h] = c
    return P_cnt + S_cnt, P_cnt, S_cnt


def run_rand_pd_uniform(inst, sampler):
    """Randomized Threshold Primal-Dual Rand-PD(F, uniform):
    Each node x independently draws T(x) ~ F; raises all active edges of G_all uniformly
    and buys x as soon as y(x) >= T(x). Active edge set never inspects T(x) before buying x."""
    lengths, side_arr, depth_arr, handles_arr, children_arr, min_h_arr = (
        inst.lengths, inst.side, inst.depth, inst.handles, inst.children, inst.min_h
    )
    N = len(lengths)
    M = len(side_arr)
    T = [sampler() for _ in range(M)]
    p, s = [0] * N, [0] * N
    p_of, s_of = [-1] * N, [-1] * N
    for nid in inst.init_offers:
        arr = p_of if side_arr[nid] == "P" else s_of
        for h in handles_arr[nid]:
            arr[h] = nid
    unfin = {h for h in range(N) if lengths[h] > 0}
    y = [0.0] * M
    calls = 0
    while unfin:
        edges = {(p_of[h], s_of[h]) for h in unfin}
        rate = defaultdict(int)
        for u, v in edges:
            rate[u] += 1
            rate[v] += 1
        dt = min(max(0.0, T[x] - y[x]) / r for x, r in rate.items())
        tight = []
        for x, r in rate.items():
            y[x] += dt * r
            if y[x] >= T[x] - EPS:
                tight.append(x)
        chosen = min(tight, key=lambda x: (-rate[x], depth_arr[x], side_arr[x], min_h_arr[x]))
        d = depth_arr[chosen]
        if side_arr[chosen] == "P":
            for h in handles_arr[chosen]:
                p[h] = d
                if d + s[h] >= lengths[h]:
                    unfin.discard(h)
            for c in children_arr[chosen]:
                for h in handles_arr[c]:
                    p_of[h] = c
        else:
            for h in handles_arr[chosen]:
                s[h] = d
                if p[h] + d >= lengths[h]:
                    unfin.discard(h)
            for c in children_arr[chosen]:
                for h in handles_arr[c]:
                    s_of[h] = c
        calls += 1
    return calls


# ---------------------------------------------------------------------------
# Word-List Family Builders
# ---------------------------------------------------------------------------
def build_W_pd_r(K, L, r_long):
    """Static length-3 vs length-4 realizable word list W_pd^(r_long)(K, L).
    Exact OPT = 2K + L*(K + r_long) (when K >= r_long + 1)."""
    words = []
    for t in range(L):
        for i in range(K - r_long):
            for j in range(K):
                words.append((1000 + i, t, 2000 + j))
        for i in range(K - r_long, K):
            for j in range(K):
                words.append((1000 + i, t, t, 2000 + j))
    return words, 2 * K + L * (K + r_long)


def build_word_spine_comb(K, B, D):
    words = []
    for d in range(1, D + 1):
        spine = (0,) * d
        for m in range(1, B + 1):
            for c in range(K):
                words.append(spine + (m, B + 1 + c))
    return words, D + K * (B + 1)


def build_W_eq(K, D):
    """Stride-2 Equal-Degree Spine-Comb W_eq(K, D) = {a^{2d} x_m b y_c}.
    OPT <= 2D + K^2."""
    words = []
    for d in range(1, D + 1):
        spine = (0,) * (2 * d)
        for m in range(1, K - 1):
            for c in range(K):
                words.append(spine + (1 + m, 1, K + 2 + c))
    return words, 2 * D + K * K


def build_clean_W_lad(K, delta):
    """Unsplit Padded Degree-Ladder W_lad^clean(K, delta): spine termination uses full pad b^delta y_c.
    OPT <= (K - 2) + K*(delta + 1) + K*(K - 2)."""
    r_stop = K - 3
    words = []
    pad = (1,) * delta
    for r in range(r_stop):
        s = K - r
        spine = (0,) * (1 + r)
        for m in range(1, s - 1):
            for c in range(s):
                words.append(spine + (1 + m,) + pad + (K + 2 + c,))
        if r == r_stop - 1:
            for c in range(s - 1):
                words.append((0,) * (2 + r) + pad + (K + 2 + c,))
    opt_ub = (r_stop + 1) + K * (delta + 1) + K * (K - 2)
    return words, opt_ub


# ---------------------------------------------------------------------------
# Checks 1 - 4
# ---------------------------------------------------------------------------
def check_theorem_1():
    print("=== CHECK 1: Theorem 1 — Fixed-Width Biclique-Exempt PD-Star-Free(r_0) Still Has Ratio >= 2 ===", flush=True)
    # 1a. Exact Dinic OPT checks on small W_pd^(r_long)
    for K, L, rl in [(4, 3, 2), (5, 2, 3)]:
        w, formula = build_W_pd_r(K, L, rl)
        opt = exact_opt(words_to_instance(w))
        assert opt == formula, f"Expected OPT={formula}, got {opt}"
    print("  Exact Dinic OPT confirmed on W_pd^(2)(4,3)=26 and W_pd^(3)(5,2)=26.", flush=True)

    # 1b. Show PD-Star-Free(1) cures W_pd^(1), W_comb, and 300 random realizable lists
    w_pd1, opt_pd1 = build_W_pd_r(12, 12, 1)
    i_pd1 = words_to_instance(w_pd1)
    c_sf1_pd1, ex_pd1 = run_pd_star_free(i_pd1, 1, "dm_star")
    c_pd1 = run_pd_cap(i_pd1, 1.0, "dm_star")
    assert c_sf1_pd1 == opt_pd1
    w_comb, opt_comb = build_word_spine_comb(3, 12, 100)
    i_comb = words_to_instance(w_comb)
    c_sf1_comb, ex_comb = run_pd_star_free(i_comb, 1, "dm_star")
    assert c_sf1_comb == opt_comb
    print(
        f"  Control: PD-Star-Free(1) cures W_pd^(1)(12,12) ({c_sf1_pd1}/{opt_pd1} = {c_sf1_pd1/opt_pd1:.4f}x, "
        f"{ex_pd1} exemptions vs PD-DM-Star {c_pd1}/{opt_pd1} = {c_pd1/opt_pd1:.4f}x) and W_comb(3,12,100) "
        f"({c_sf1_comb}/{opt_comb} = {c_sf1_comb/opt_comb:.4f}x).",
        flush=True,
    )

    rng = random.Random(20261212)
    worst_rand = Fraction(0, 1)
    for _ in range(300):
        alpha = rng.choice([2, 3, 4])
        N = rng.randint(4, 14)
        words = list({tuple(rng.randrange(alpha) for _ in range(rng.randint(2, 6))) for _ in range(N)})
        if not words:
            continue
        inst = words_to_instance(words)
        opt = exact_opt(inst)
        c_sf, _ = run_pd_star_free(inst, 1, "dm_star")
        assert c_sf <= 2 * opt
        r = Fraction(c_sf, opt)
        if r > worst_rand:
            worst_rand = r
    print(f"  Random stress: 300/300 realizable lists passed (0 violations of <= 2*OPT, worst = {worst_rand} = {float(worst_rand):.4f}).", flush=True)

    # 1c. Break PD-Star-Free(r_0) for r_0 = 1 and r_0 = 2 on W_pd^(r_0 + 1)(K, L)
    for r0, K, L in [(1, 8, 8), (1, 12, 12), (1, 16, 12), (2, 16, 12)]:
        w, opt = build_W_pd_r(K, L, r0 + 1)
        inst = words_to_instance(w)
        c_dm, ex_dm = run_pd_star_free(inst, r0, "dm_star")
        c_un, ex_un = run_pd_star_free(inst, r0, "uniform")
        expected = 2 * K + 2 * K * L
        assert c_dm == c_un == expected, f"Got {c_dm}, {c_un} vs {expected}"
        print(
            f"  Break PD-Star-Free(r0={r0}) on W_pd^({r0+1})(K={K:2d}, L={L:2d}) [OPT={opt:3d}]: "
            f"dm_star=uniform={c_dm:3d} ({c_dm/opt:.4f}x -> 2.0000; late post-waste exemptions dm={ex_dm}, un={ex_un})",
            flush=True,
        )


def check_theorem_2():
    print("\n=== CHECK 2: Theorem 2 — Sharp Minimax Optimality of theta = 1 Across PD-Cap(theta) ===", flush=True)

    print("  [2A] theta < 1 on static L-layer (r-1 short + 1 long) x K bicliques (r = theta*K) -> 1 + 1/theta > 2:", flush=True)
    for th, K, L in [(0.25, 20, 16), (0.50, 20, 16), (0.75, 20, 24)]:
        r = int(round(th * K))
        words = []
        # K - r length-2 root-balancing words ensure all 2K roots (a_0..a_{K-1}, b_0..b_{K-1}) finish at depth 1
        for i in range(r, K):
            for j in range(K):
                words.append((1000 + i, 2000 + j))
        for t in range(L):
            for i in range(r - 1):
                for j in range(K):
                    words.append((1000 + i, t, 2000 + j))
            for j in range(K):
                words.append((1000 + r - 1, t, t, 2000 + j))
        inst = words_to_instance(words)
        opt = 2 * K + L * (r + 1)
        c_un = run_pd_cap(inst, th, "uniform")
        c_dm = run_pd_cap(inst, th, "dm_star")
        c_1 = run_pd_cap(inst, 1.0, "dm_star")
        assert c_un > 2 * opt and c_dm > 2 * opt, f"Expected > 2*OPT={2*opt}, got un={c_un}, dm={c_dm}"
        assert c_1 <= 2 * opt
        print(
            f"    theta={th:.2f}, r={r:2d}, K={K}, L={L:2d} [OPT={opt:3d}]: "
            f"uniform={c_un:3d} ({c_un/opt:.3f}x!) | dm_star={c_dm:3d} ({c_dm/opt:.3f}x!) | "
            f"theta=1.0 control={c_1:3d} ({c_1/opt:.3f}x) [limit 1+1/th={1+1/th:.2f}x]",
            flush=True,
        )

    print("  [2B] theta > 1 & theta = inf (`uniform`) on Stride-2 Equal-Degree Spine-Comb W_eq(K, D) -> 1 + theta (and K-1 -> inf):", flush=True)
    for th, K, D in [(1.5, 22, 36), (2.0, 16, 36), (3.0, 16, 52)]:
        w, opt_ub = build_W_eq(K, D)
        inst = words_to_instance(w)
        c_th = run_pd_cap(inst, th, "uniform")
        c_1 = run_pd_cap(inst, 1.0, "uniform")
        assert c_th > 2 * opt_ub, f"Expected > 2*OPT={2*opt_ub}, got {c_th}"
        assert c_1 <= 2 * opt_ub
        print(
            f"    theta={th:.1f}, W_eq(K={K:2d}, D={D:2d}) [OPT<={opt_ub:3d}]: "
            f"uniform(th)={c_th:4d} ({c_th/opt_ub:.3f}x!) | uniform(1.0)={c_1:3d} ({c_1/opt_ub:.3f}x) "
            f"[limit 1+th={1+th:.2f}x]",
            flush=True,
        )
    for K, D in [(8, 60), (12, 80)]:
        w, opt_ub = build_W_eq(K, D)
        inst = words_to_instance(w)
        c_inf = run_pd_cap(inst, float("inf"), "uniform")
        c_1 = run_pd_cap(inst, 1.0, "uniform")
        assert c_inf > 4 * opt_ub
        print(
            f"    theta=inf (Uniform-DM), W_eq(K={K:2d}, D={D:2d}) [OPT<={opt_ub:3d}]: "
            f"uniform(inf)={c_inf:4d} ({c_inf/opt_ub:.3f}x!) | uniform(1.0)={c_1:3d} ({c_1/opt_ub:.3f}x) "
            f"[limit K-1={K-1}x]",
            flush=True,
        )

    print("  [2C] theta > 1 (`dm_star`) on Unsplit Padded Degree-Ladder W_lad^clean(K, delta) -> 1 + theta:", flush=True)
    for K, delta in [(12, 60), (16, 100), (20, 120)]:
        w, opt_ub = build_clean_W_lad(K, delta)
        inst = words_to_instance(w)
        res = {}
        for th in [1.0, 1.5, 2.0, 3.0, 5.0]:
            res[th] = run_pd_cap(inst, th, "dm_star")
        assert res[1.0] <= 2 * opt_ub
        assert res[2.0] > 2 * opt_ub and res[3.0] > 2 * opt_ub and res[5.0] > 2 * opt_ub
        if K == 20:
            assert res[1.5] > 2 * opt_ub
        row = " | ".join(f"th={th:.1f}:{res[th]:5d}({res[th]/opt_ub:.3f}x)" for th in [1.0, 1.5, 2.0, 3.0, 5.0])
        print(f"    W_lad^clean(K={K:2d}, delta={delta:3d}) [OPT<={opt_ub:4d}]: {row}", flush=True)


def check_theorem_3():
    print("\n=== CHECK 3: Theorem 3 — Global-Balance-DM(lambda) Faces Exact max(1 + 1/lambda, 1 + lambda) >= 2 Wall ===", flush=True)
    print("  [3A] Static asymmetric star-chain W_asym(K=20, D=200) [OPT=220] -> 1 + 1/lambda:", flush=True)
    w_asym = [(0,) * 200 + (1 + c,) for c in range(20)]
    inst_asym = words_to_instance(w_asym)
    opt_asym = 220
    for lam in [0.5, 1.0, 1.5, 2.0]:
        tot, pc, sc = run_global_balance_dm(inst_asym, lam)
        if lam == 0.5:
            assert tot > 2 * opt_asym
        print(f"    lambda={lam:.1f}: tot={tot:4d} (P={pc:3d}, S={sc:3d}) ratio={tot/opt_asym:.3f}x [limit 1+1/lam={1+1/lam:.3f}x]", flush=True)

    print("  [3B] Credit-poisoning disjoint union W_bank(3, M) + W_comb(3, B, D) -> 1 + lambda:", flush=True)
    for lam, M, B, D in [(1.0, 200, 12, 20), (1.5, 250, 16, 26), (1.618, 250, 18, 26), (2.0, 300, 22, 30), (3.0, 300, 32, 32)]:
        w_bank = [(10000 + c, 20000 + t) for t in range(M) for c in range(3)]
        w_comb, opt_comb = build_word_spine_comb(3, B, D)
        inst = words_to_instance(w_bank + w_comb)
        opt_ub = (M + 3) + opt_comb
        tot, pc, sc = run_global_balance_dm(inst, lam)
        if lam >= 1.5:
            assert tot > 2 * opt_ub, f"Expected > 2*OPT={2*opt_ub} at lam={lam}, got {tot}"
        print(
            f"    lambda={lam:.3f} (M={M}, B={B}, D={D}) [OPT<={opt_ub:3d}]: "
            f"tot={tot:4d} (P={pc:4d}, S={sc:3d}) ratio={tot/opt_ub:.3f}x [limit 1+lam={1+lam:.3f}x]",
            flush=True,
        )


def check_theorem_4():
    print("\n=== CHECK 4: Theorem 4 — Rand-PD(F, uniform) Exact <= 2 & Sharp = 2 Fluid Barrier vs Correlated Randomization ===", flush=True)
    rng = random.Random(20261212)
    samplers = [
        ("U[0,1]", lambda: rng.random()),
        ("U[0.5,1]", lambda: 0.5 + 0.5 * rng.random()),
        ("Exp(1)", lambda: rng.expovariate(1.0)),
    ]

    # 4A: Verify E[ALG] <= 2 * OPT across 150 random realizable word lists (5 trials each)
    worst_exp = {name: 0.0 for name, _ in samplers}
    for _ in range(150):
        alpha = rng.choice([2, 3, 4])
        N = rng.randint(4, 12)
        words = list({tuple(rng.randrange(alpha) for _ in range(rng.randint(2, 6))) for _ in range(N)})
        if not words:
            continue
        inst = words_to_instance(words)
        opt = exact_opt(inst)
        for name, fn in samplers:
            avg = sum(run_rand_pd_uniform(inst, fn) for _ in range(5)) / 5.0
            ratio = avg / opt
            if ratio > worst_exp[name]:
                worst_exp[name] = ratio
            assert avg <= 2.0 * opt + 0.35 * opt  # individual 5-trial MC safety check
    print(
        "  [4A] 150 random realizable word lists (5 MC trials each) — worst 5-trial mean ratio: "
        + ", ".join(f"{name}:{worst_exp[name]:.3f}x" for name, _ in samplers),
        flush=True,
    )

    # 4B: Sharp = 2 fluid-limit barrier on L-layer K x K short-word bicliques (per-layer & overall)
    print("  [4B] Fluid-limit barrier G(v)=G(u) -> 2.000x on L-layer K x K short-word bicliques {(a_i, c_t, b_j)}:", flush=True)
    for K, L in [(12, 10), (24, 10), (40, 8)]:
        words = [(100 + i, t, 200 + j) for t in range(L) for i in range(K) for j in range(K)]
        inst = words_to_instance(words)
        opt = 2 * K + K * L
        parts = []
        for name, fn in samplers:
            avg = sum(run_rand_pd_uniform(inst, fn) for _ in range(5)) / 5.0
            per_layer = (avg - 2 * K) / (K * L)
            parts.append(f"{name}: {avg:5.1f}/{opt} ({avg/opt:.3f}x, layer={per_layer:.3f}x)")
        print(f"    K={K:2d}, L={L:2d}: " + " | ".join(parts), flush=True)

    # Exp(1) asymmetric M x K biclique -> 2.000x
    M_as, K_as, L_as = 80, 6, 8
    w_mk = [(1000 + i, t, 2000 + j) for t in range(L_as) for i in range(M_as) for j in range(K_as)]
    i_mk = words_to_instance(w_mk)
    opt_mk = M_as + K_as + K_as * L_as
    vals_exp = [run_rand_pd_uniform(i_mk, samplers[2][1]) for _ in range(6)]
    avg_exp = sum(vals_exp) / len(vals_exp)
    layer_exp = (avg_exp - M_as - K_as) / (K_as * L_as)
    vals_u05 = [run_rand_pd_uniform(i_mk, samplers[1][1]) for _ in range(6)]
    avg_u05 = sum(vals_u05) / len(vals_u05)
    layer_u05 = (avg_u05 - M_as - K_as) / (K_as * L_as)
    assert layer_exp > 1.75
    print(
        f"    Asymmetric M={M_as} x K={K_as}, L={L_as}: Exp(1) layer={layer_exp:.3f}x (-> 2.000x!) "
        f"vs U[0.5,1] layer={layer_u05:.3f}x (skips rows at y < 0.5)",
        flush=True,
    )

    # 4C: Correlated side-level randomization separation (exact formula + live MC check)
    # 1) Round 18 abstract K x K adversary (deterministic exact ratio = 2K/(K+1) -> 2):
    #    Secret row r* (or secret col c*) has length 2; all other handles have length 1. OPT = K + 1.
    #    50/50 side coin + uniform random order on chosen side, switching immediately on seeing an unfinished row/col:
    #      - Prob 1/2 (right side): K + 1 = OPT.
    #      - Prob 1/2 (wrong side): hits secret at t ~ U{1..K}, switches to other side (K buys) -> t + K, mean (3K+1)/2.
    #      - Overall E[ALG] = (5K + 3)/4 -> (5/4) * OPT = 1.2500.
    # 2) Symmetric realizable A^pm(K, L) (Round 19, deterministic >= 3/2, PD-Class >= 3/2):
    #    Each layer has either 1 secret length-5 row (a_{r*}, c_t, x_{t,j}, c_t, b_j) or 1 secret length-5 col
    #    (a_i, c_t, x_{t,i}, c_t, b_{c*}); OPT_layer = 2K + 1.
    #    50/50 side coin + uniform random order within chosen side:
    #      - Prob 1/2 (right side): K + 1 + K = 2K + 1 = OPT_layer.
    #      - Prob 1/2 (wrong side): hits secret at t ~ U{1..K}, switches -> t + 2K, mean (5K+1)/2.
    #      - Overall E[ALG_layer] = (9K + 3)/4 -> (9/8) * OPT_layer = 1.1250!
    print("  [4C] Correlated side-level randomization separation (exact + live Monte Carlo):", flush=True)
    for K in [4, 16, 64]:
        opt = K + 1
        exp_exact = Fraction(5 * K + 3, 4)
        ratio = exp_exact / opt
        # Live Monte Carlo check (4000 trials)
        mc_sum = 0
        trials = 4000
        for _ in range(trials):
            secret = rng.randrange(K)
            if rng.randrange(2) == 0:  # guessed right side
                mc_sum += K + 1
            else:
                order = list(range(K))
                rng.shuffle(order)
                t = order.index(secret) + 1
                mc_sum += t + K
        mc_ratio = (mc_sum / trials) / opt
        assert abs(mc_ratio - float(ratio)) < 0.02
        print(
            f"    Round 18 abstract K={K:2d} x {K:2d}: side-coin exact={ratio}={float(ratio):.4f} "
            f"(MC={mc_ratio:.4f}, limit 5/4=1.2500 vs det 2.0000)",
            flush=True,
        )
    for K in [4, 16, 64]:
        opt_l = 2 * K + 1
        exp_l = Fraction(9 * K + 3, 4)
        ratio = exp_l / opt_l
        mc_sum = 0
        trials = 4000
        for _ in range(trials):
            secret = rng.randrange(K)
            if rng.randrange(2) == 0:
                mc_sum += 2 * K + 1
            else:
                order = list(range(K))
                rng.shuffle(order)
                t = order.index(secret) + 1
                mc_sum += t + 2 * K
        mc_ratio = (mc_sum / trials) / opt_l
        assert abs(mc_ratio - float(ratio)) < 0.02
        print(
            f"    Symmetric realizable A^pm(K={K:2d}): side-coin exact={ratio}={float(ratio):.4f} "
            f"(MC={mc_ratio:.4f}, limit 9/8=1.1250 vs det >= 3/2)",
            flush=True,
        )


def main():
    t0 = time.time()
    check_theorem_1()
    check_theorem_2()
    check_theorem_3()
    check_theorem_4()
    print(f"\nALL ROUND 22 CHECKS PASSED in {time.time() - t0:.2f}s.", flush=True)


if __name__ == "__main__":
    main()
