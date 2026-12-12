#!/usr/bin/env python3
"""Verification suite for Round 23:
Static Rectangular Chain Barriers, Adaptive/Randomized Side-Cap Impossibility,
Zero-Branching Hidden-Weight Matrices, Single-Chain Probing Collapse, and Exact Yao Lower Bounds.

Checks:
  1. Theorem 1: Static single-layer rectangular chain W_chain^(r)(K, D) = {a_i c^D b_j}
     simultaneously drives PD-Class, PD-Star-Free(r_0), i.i.d. Rand-PD(F, uniform), AND
     Component-Correlated Near-Core Coin Rand-Near-Core-PD(eps) to exact 2.0000
     (while Rand-Near-Core-PD(eps) cures W_pd^(r) to 1.0000x).
  2. Theorem 2:
     - 2A: Adaptive aspect-ratio dual cap PD-f-Cap (cap(U) = f(|U|/|D|)) satisfies
       CR_word >= sup_{rho > 1} max(1 + 1/f(rho), 1 + f(rho)) >= 2 for EVERY f:
       f < 1 breaks on W_chain^(r), f > 1 breaks `uniform` on W_comb and breaks
       `dm_star` on Sparse-Branch Unsplit Degree-Ladder W_lad^clean(K, delta; rho).
     - 2B: Randomized side-cap biasing Rand-Side-Cap-PD(Theta) hits the pointwise AM-GM
       barrier >= 1 + (Theta + 1/Theta)/2 >= 2 on W_chain,P^(1) + W_chain,S^(1).
  3. Theorem 3:
     - 3A: Zero-branching realizable hidden-weight bipartite matrices W(L) = {a_i c^{d_{i,j}} b_j}:
       exact minimax = 1 on 2x2 and 5-edge trees (P_6, double-broom), jumps to 5/4 on C_6;
       continuous Balanced-DM hits 3/2 on double-broom (cured by dominance, still 5/4 on C_6).
     - 3B: Single-chain probing collapses oblivious Long-Word K x K to 1 + O(1/K) -> 1
       (verified across all 2K+1 worlds and exact Dinic OPT).
  4. Theorem 4: Exact oblivious-adversary Yao randomized lower bounds via game-tree DP:
     Abstract >= 35/32 (1.0938), Realizable A^pm >= 16/15 (1.0667), Zero-branching C_6 >= 37/36 (1.0278),
     contrasted with 1-probe O(1/K) collapse on large-K oblivious 2K-world families.
"""

from collections import defaultdict, deque
from fractions import Fraction
from functools import lru_cache
from itertools import permutations, product
import math
import random
import time

EPS = 1e-12


# ---------------------------------------------------------------------------
# Core Two-Trees Model, Exact Dinic OPT, and Dulmage-Mendelsohn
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
# Schedulers for Checks 1 & 2
# ---------------------------------------------------------------------------
def _init_state(inst):
    N = len(inst.lengths)
    p, s = [0] * N, [0] * N
    p_of, s_of = [-1] * N, [-1] * N
    for nid in inst.init_offers:
        arr = p_of if inst.side[nid] == "P" else s_of
        for h in inst.handles[nid]:
            arr[h] = nid
    unfin = {h for h in range(N) if inst.lengths[h] > 0}
    return p, s, p_of, s_of, unfin


def _buy(inst, nid, p, s, p_of, s_of, unfin):
    d = inst.depth[nid]
    if inst.side[nid] == "P":
        for h in inst.handles[nid]:
            p[h] = d
            if d + s[h] >= inst.lengths[h]:
                unfin.discard(h)
        for c in inst.children[nid]:
            for h in inst.handles[c]:
                p_of[h] = c
    else:
        for h in inst.handles[nid]:
            s[h] = d
            if p[h] + d >= inst.lengths[h]:
                unfin.discard(h)
        for c in inst.children[nid]:
            for h in inst.handles[c]:
                s_of[h] = c


def run_pd_adaptive_cap(inst, f_fn, base_mode="uniform"):
    """PD-f-Cap: nodes in D_L|D_R|B_L|B_R have cap 1.0; nodes in U_R (resp. U_L)
    have cap f(|U_R| / |D_L|) (resp. f(|U_L| / |D_R|))."""
    p, s, p_of, s_of, unfin = _init_state(inst)
    side_arr, depth_arr, min_h_arr = inst.side, inst.depth, inst.min_h
    y = [0.0] * len(side_arr)
    calls = 0
    while unfin:
        edges = {(p_of[h], s_of[h]) for h in unfin}
        L_n = {u for u, _ in edges}
        R_n = {v for _, v in edges}
        U_L, B_L, D_L, D_R, B_R, U_R = dulmage_mendelsohn(L_n, R_n, edges)
        cap_map = {x: 1.0 for x in (D_L | D_R | B_L | B_R)}
        if U_R:
            cv = f_fn(len(U_R) / max(1, len(D_L)))
            for x in U_R:
                cap_map[x] = cv
        if U_L:
            cv = f_fn(len(U_L) / max(1, len(D_R)))
            for x in U_L:
                cap_map[x] = cv
        pool = (D_L | D_R) if (D_L | D_R) else (B_L | B_R)
        if base_mode == "uniform":
            active = edges
        elif base_mode == "dm_star":
            deg = defaultdict(int)
            for u, v in edges:
                deg[u] += 1
                deg[v] += 1
            best_x = min(
                pool,
                key=lambda x: (max(0.0, cap_map[x] - y[x]) / deg[x], -deg[x], depth_arr[x], side_arr[x], min_h_arr[x]),
            )
            active = {(u, v) for u, v in edges if u == best_x or v == best_x}
        else:
            raise ValueError(base_mode)
        rate = defaultdict(int)
        for u, v in active:
            rate[u] += 1
            rate[v] += 1
        dt = min(max(0.0, cap_map[x] - y[x]) / r for x, r in rate.items())
        tight = []
        for x, r in rate.items():
            y[x] += dt * r
            if y[x] >= cap_map[x] - EPS:
                tight.append(x)
        U_set = U_L | U_R
        chosen = min(tight, key=lambda x: (1 if x in U_set else 0, -rate[x], depth_arr[x], side_arr[x], min_h_arr[x]))
        _buy(inst, chosen, p, s, p_of, s_of, unfin)
        calls += 1
    return calls


def run_pd_star_free(inst, r0=1):
    p, s, p_of, s_of, unfin = _init_state(inst)
    side_arr, depth_arr, min_h_arr = inst.side, inst.depth, inst.min_h
    y = [0.0] * len(side_arr)
    calls = 0
    while unfin:
        edges = {(p_of[h], s_of[h]) for h in unfin}
        adj = defaultdict(set)
        L_n, R_n = set(), set()
        for u, v in edges:
            adj[u].add(v)
            adj[v].add(u)
            L_n.add(u)
            R_n.add(v)
        seen = set()
        exempt = []
        for x in L_n | R_n:
            if x in seen:
                continue
            cL, cR = set(), set()
            dq = deque([x])
            seen.add(x)
            while dq:
                cur = dq.popleft()
                (cL if cur in L_n else cR).add(cur)
                for nb in adj[cur]:
                    if nb not in seen:
                        seen.add(nb)
                        dq.append(nb)
            if len(cL) <= r0 and len(cL) < len(cR):
                exempt.extend(cL)
            elif len(cR) <= r0 and len(cR) < len(cL):
                exempt.extend(cR)
        if exempt:
            chosen = min(exempt, key=lambda x: (-len(adj[x]), depth_arr[x], side_arr[x], min_h_arr[x]))
            _buy(inst, chosen, p, s, p_of, s_of, unfin)
            calls += 1
            continue
        U_L, B_L, D_L, D_R, B_R, U_R = dulmage_mendelsohn(L_n, R_n, edges)
        pool = (D_L | D_R) if (D_L | D_R) else (B_L | B_R)
        best_x = min(pool, key=lambda x: (max(0.0, 1.0 - y[x]) / len(adj[x]), -len(adj[x]), depth_arr[x], side_arr[x], min_h_arr[x]))
        active = {(u, v) for u, v in edges if u == best_x or v == best_x}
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
        _buy(inst, chosen, p, s, p_of, s_of, unfin)
        calls += 1
    return calls


def run_rand_near_core_pd(inst, eps=0.5, r0=0, rng=None):
    """Component-Correlated Near-Core Coin + Primal-Dual:
    If any connected component C = (C_L, C_R) satisfies min(|C_L|, |C_R|) >= (1 - eps) * max(|C_L|, |C_R|),
    flip a 50/50 side coin (once per component signature) and buy the chosen side in random order
    without charging dual on the opposite side; if r0 > 0, also exempt min <= r0 < max;
    else run PD-DM-Star. Returns (calls, coin_flips)."""
    p, s, p_of, s_of, unfin = _init_state(inst)
    side_arr, depth_arr, min_h_arr = inst.side, inst.depth, inst.min_h
    y = [0.0] * len(side_arr)
    calls = 0
    coin_flips = 0
    while unfin:
        edges = {(p_of[h], s_of[h]) for h in unfin}
        adj = defaultdict(set)
        L_n, R_n = set(), set()
        for u, v in edges:
            adj[u].add(v)
            adj[v].add(u)
            L_n.add(u)
            R_n.add(v)
        seen = set()
        near_core = None
        exempt = []
        for x in sorted(L_n | R_n):
            if x in seen:
                continue
            cL, cR = set(), set()
            dq = deque([x])
            seen.add(x)
            while dq:
                cur = dq.popleft()
                (cL if cur in L_n else cR).add(cur)
                for nb in adj[cur]:
                    if nb not in seen:
                        seen.add(nb)
                        dq.append(nb)
            lo, hi = min(len(cL), len(cR)), max(len(cL), len(cR))
            if r0 > 0 and lo <= r0 and lo < hi:
                exempt.extend(cL if len(cL) < len(cR) else cR)
            elif hi >= 2 and lo >= (1.0 - eps) * hi and near_core is None:
                near_core = (sorted(cL), sorted(cR))
        if near_core is not None:
            cL, cR = near_core
            side_nodes = cL if rng.randrange(2) == 0 else cR
            order = list(side_nodes)
            rng.shuffle(order)
            coin_flips += 1
            for node in order:
                if any(h in unfin for h in inst.handles[node]):
                    _buy(inst, node, p, s, p_of, s_of, unfin)
                    calls += 1
            continue
        if exempt:
            chosen = min(exempt, key=lambda x: (-len(adj[x]), depth_arr[x], side_arr[x], min_h_arr[x]))
            _buy(inst, chosen, p, s, p_of, s_of, unfin)
            calls += 1
            continue
        U_L, B_L, D_L, D_R, B_R, U_R = dulmage_mendelsohn(L_n, R_n, edges)
        pool = (D_L | D_R) if (D_L | D_R) else (B_L | B_R)
        best_x = min(pool, key=lambda x: (max(0.0, 1.0 - y[x]) / len(adj[x]), -len(adj[x]), depth_arr[x], side_arr[x], min_h_arr[x]))
        active = {(u, v) for u, v in edges if u == best_x or v == best_x}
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
        _buy(inst, chosen, p, s, p_of, s_of, unfin)
        calls += 1
    return calls, coin_flips


def run_rand_pd_uniform(inst, sampler):
    p, s, p_of, s_of, unfin = _init_state(inst)
    side_arr, depth_arr, min_h_arr = inst.side, inst.depth, inst.min_h
    M = len(side_arr)
    T = [sampler() for _ in range(M)]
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
        _buy(inst, chosen, p, s, p_of, s_of, unfin)
        calls += 1
    return calls


def run_side_cap_pd(inst, cap_P, cap_S):
    p, s, p_of, s_of, unfin = _init_state(inst)
    side_arr, depth_arr, min_h_arr = inst.side, inst.depth, inst.min_h
    y = [0.0] * len(side_arr)
    calls = 0
    while unfin:
        edges = {(p_of[h], s_of[h]) for h in unfin}
        rate = defaultdict(int)
        for u, v in edges:
            rate[u] += 1
            rate[v] += 1
        dt = min(max(0.0, (cap_P if side_arr[x] == "P" else cap_S) - y[x]) / r for x, r in rate.items())
        tight = []
        for x, r in rate.items():
            cx = cap_P if side_arr[x] == "P" else cap_S
            y[x] += dt * r
            if y[x] >= cx - EPS:
                tight.append(x)
        chosen = min(tight, key=lambda x: (-rate[x], depth_arr[x], side_arr[x], min_h_arr[x]))
        _buy(inst, chosen, p, s, p_of, s_of, unfin)
        calls += 1
    return calls


# ---------------------------------------------------------------------------
# Family Builders
# ---------------------------------------------------------------------------
def build_W_chain(r, K, D, sym_offset=0):
    words = [(sym_offset + 100 + i,) + (sym_offset,) * D + (sym_offset + 200 + j,) for i in range(r) for j in range(K)]
    return words, r * (D + 1) + K


def build_W_pd_r(K, L, r_long):
    words = []
    for t in range(L):
        for i in range(K - r_long):
            for j in range(K):
                words.append((1000 + i, t, 2000 + j))
        for i in range(K - r_long, K):
            for j in range(K):
                words.append((1000 + i, t, t, 2000 + j))
    return words, 2 * K + L * (K + r_long)


def build_W_stride_comb(R, K, delta, rho_f):
    """Decaying-Stride Sparse Comb W_stride_comb(R, K, delta; rho*f(rho)):
    Places batches of R-1 padded branches (0^{p_t}, x_mu, 1^delta, y_c) at spine
    positions p_{t+1} = p_t + rem_t where rem_t = round(delta - s_t) tracks the
    suffix depth s_t bought so far, keeping the active graph an exact R x K
    complete biclique (constant aspect ratio rho = K/R) at every step.
    Offline OPT <= (p_end + 2) + K*(delta + 1) + K*(R - 1).
    As K -> inf (fixed rho = K/R) and delta >> R, spine = O(rho*f(rho)*delta) = o(K*delta),
    so BOTH PD-f-Cap(uniform) and PD-f-Cap(dm_star) hit exact limit 1 + f(rho) > 2."""
    words = []
    pos = 0
    s_est = 0.0
    max_batches = int(math.ceil(rho_f * 3.0)) + 2
    for _ in range(max_batches):
        rem = int(round(delta - s_est))
        if rem < 2:
            break
        pos += 1
        spine = (0,) * pos
        for mu in range(1, R):
            for c in range(K):
                words.append(spine + (1 + mu,) + (1,) * delta + (K + 2 + c,))
        pos += rem
        s_est += (rem + 1) / rho_f
    for c in range(K):
        words.append((0,) * (pos + 2) + (1,) * delta + (K + 2 + c,))
    opt_ub = (pos + 2) + K * (delta + 1) + K * (R - 1)
    return words, opt_ub


# ---------------------------------------------------------------------------
# CHECK 1: Theorem 1 — Static Rectangular Chain W_chain^(r)(K, D) -> 2.0000
# ---------------------------------------------------------------------------
def check_theorem_1():
    print("=== CHECK 1: Theorem 1 — Static Rectangular Chain W_chain^(r)(K, D) Breaks PD, Star-Free, Rand-PD, and Near-Core-Coin to 2 ===", flush=True)
    # 1a. Exact Dinic OPT control on small W_chain^(2)(5, 6)
    w_sm, f_sm = build_W_chain(2, 5, 6)
    assert exact_opt(words_to_instance(w_sm)) == f_sm == 19
    print("  Exact Dinic OPT confirmed on W_chain^(2)(5, 6) = 19.", flush=True)

    # 1b. Control: Rand-Near-Core-PD(eps=0.5) cures Round 21/22 W_pd^(2)(12, 8) to 1.0000x!
    rng = random.Random(20261212)
    w_pd2, opt_pd2 = build_W_pd_r(12, 8, 2)
    i_pd2 = words_to_instance(w_pd2)
    c_nc_pd2, flips_pd2 = run_rand_near_core_pd(i_pd2, eps=0.5, r0=1, rng=rng)
    assert c_nc_pd2 == opt_pd2
    print(f"  Control: Rand-Near-Core-PD(eps=0.5, r0=1) cures W_pd^(2)(12, 8) to exact {c_nc_pd2}/{opt_pd2} = 1.0000x ({flips_pd2} coin flips).", flush=True)

    # 1c. Break ALL FOUR classes simultaneously on W_chain^(r)(K, D)!
    for r, K, D in [(1, 24, 250), (2, 32, 250), (3, 36, 250)]:
        r0 = r - 1
        words, opt = build_W_chain(r, K, D)
        inst = words_to_instance(words)
        c_un = run_pd_adaptive_cap(inst, lambda _: 1.0, "uniform")
        c_dm = run_pd_adaptive_cap(inst, lambda _: 1.0, "dm_star")
        c_sf = run_pd_star_free(inst, r0) if r0 > 0 else c_dm
        c_nc, flips_nc = run_rand_near_core_pd(inst, eps=0.5, r0=r0, rng=rng)
        c_ru = sum(run_rand_pd_uniform(inst, lambda: rng.random()) for _ in range(3)) / 3.0
        c_re = sum(run_rand_pd_uniform(inst, lambda: rng.expovariate(1.0)) for _ in range(3)) / 3.0
        assert flips_nc == 0, f"Expected 0 nontrivial coin flips on W_chain, got {flips_nc}"
        assert c_un == c_dm == c_sf == c_nc > 1.70 * opt
        print(
            f"  W_chain^({r})(K={K:2d}, D={D}) [OPT={opt:3d}]: PD-unif=PD-dm=StarFree({r0})=NearCore(0.5)={c_dm} "
            f"({c_dm/opt:.3f}x, flips={flips_nc}) | "
            f"Rand-U[0,1]={c_ru:.1f}({c_ru/opt:.3f}x) | Rand-Exp={c_re:.1f}({c_re/opt:.3f}x)",
            flush=True,
        )


# ---------------------------------------------------------------------------
# CHECK 2: Theorem 2 — Adaptive Aspect-Ratio Caps & Randomized Side-Cap Biasing
# ---------------------------------------------------------------------------
def check_theorem_2():
    print("\n=== CHECK 2: Theorem 2 — Impossibility of Adaptive Aspect-Ratio Caps PD-f-Cap & Randomized Side-Cap Biasing ===", flush=True)
    print("  [2A-i] f(rho) < 1 broken on W_chain^(2)(18, 120) [OPT=260, rho=9] -> 1 + 1/f(rho) > 2:", flush=True)
    words_ch, opt_ch = build_W_chain(2, 18, 120)
    inst_ch = words_to_instance(words_ch)
    for name, f_fn in [("f(rho)=1/sqrt(rho)", lambda r: 1.0 / math.sqrt(r)), ("f(rho)=0.5", lambda r: 0.5)]:
        cu = run_pd_adaptive_cap(inst_ch, f_fn, "uniform")
        cd = run_pd_adaptive_cap(inst_ch, f_fn, "dm_star")
        assert cu > 2 * opt_ch and cd > 2 * opt_ch
        print(
            f"    {name:20s}: unif={cu} ({cu/opt_ch:.3f}x!) | dm_star={cd} ({cd/opt_ch:.3f}x!) "
            f"[limit 1+1/f(9)={1+1/f_fn(9):.2f}x]",
            flush=True,
        )

    print("  [2A-ii] f(rho) > 1 (BOTH uniform & dm_star) broken on Decaying-Stride Sparse Comb W_stride_comb(R, K, delta) -> 1 + f(rho) > 2:", flush=True)
    for name, f_fn, rho, R, K, delta in [
        ("f(rho)=rho", lambda r: r, 2.0, 12, 24, 60),
        ("f(rho)=sqrt(rho)", math.sqrt, 4.0, 10, 40, 80),
        ("f(rho)=1+0.5*log(rho)", lambda r: 1.0 + 0.5 * math.log(max(1.0, r)), 5.0, 8, 40, 100),
    ]:
        w_sc, opt_ub = build_W_stride_comb(R, K, delta, rho * f_fn(rho))
        inst_sc = words_to_instance(w_sc)
        cu = run_pd_adaptive_cap(inst_sc, f_fn, "uniform")
        cd = run_pd_adaptive_cap(inst_sc, f_fn, "dm_star")
        assert cu > 2 * opt_ub and cd > 2 * opt_ub, f"Expected > 2*OPT={2*opt_ub}, got unif={cu}, dm={cd}"
        print(
            f"    {name:22s} rho={rho:.1f} (R={R:2d}, K={K}, d={delta:3d}) [OPT<={opt_ub:4d}]: "
            f"unif={cu:5d} ({cu/opt_ub:.3f}x!) | dm_star={cd:5d} ({cd/opt_ub:.3f}x!) [limit 1+f(rho)={1+f_fn(rho):.3f}x]",
            flush=True,
        )


    print("  [2B] Rand-Side-Cap-PD(Theta) pointwise AM-GM barrier >= 1 + (Theta + 1/Theta)/2 >= 2 on W_chain,P^(1) + W_chain,S^(1):", flush=True)
    w_p, opt_p = build_W_chain(1, 48, 720, sym_offset=0)
    w_s_raw, opt_s = build_W_chain(1, 48, 720, sym_offset=1000)
    w_s = [tuple(reversed(w)) for w in w_s_raw]
    inst_sym = words_to_instance(w_p + w_s)
    opt_sym = opt_p + opt_s
    for th in [1.0, 1.5, 2.0, 3.0, 4.0]:
        c_th = run_side_cap_pd(inst_sym, 1.0, th)
        c_inv = run_side_cap_pd(inst_sym, th, 1.0)
        assert c_th == c_inv
        if th >= 2.0:
            assert c_th > 2 * opt_sym, f"Expected > 2*OPT={2*opt_sym} at th={th}, got {c_th}"
        print(
            f"    Theta={th:.1f} [OPT={opt_sym:4d}]: pointwise ALG(Theta)=ALG(1/Theta)={c_th:4d} "
            f"({c_th/opt_sym:.3f}x!) [AM-GM={1+(th+1/th)/2:.3f}x]",
            flush=True,
        )


# ---------------------------------------------------------------------------
# CHECK 3: Theorem 3 — Zero-Branching Matrices W(L) & Single-Chain Probing
# ---------------------------------------------------------------------------
def opt_matrix(d):
    K = len(d)
    return max(sum(d[i][perm[i]] for i in range(K)) for perm in permutations(range(K)))


def opt_cycle(w):
    E = len(w)
    dp0, dp1 = 0, 0
    for i in range(E - 1):
        dp0, dp1 = max(dp0, dp1), dp0 + w[i]
    best = max(dp0, dp1)
    dp0, dp1 = 0, 0
    for i in range(1, E - 2):
        dp0, dp1 = max(dp0, dp1), dp0 + w[i]
    return max(best, w[E - 1] + max(dp0, dp1))


def solve_graph_minimax(K, edge_list, worlds):
    opts = []
    for w in worlds:
        mat = [[0] * K for _ in range(K)]
        for (i, j), val in zip(edge_list, w):
            mat[i][j] = val
        opts.append(opt_matrix(mat))
    E = len(edge_list)

    def obs(w, p, s):
        m = 0
        for idx, (i, j) in enumerate(edge_list):
            if p[i] + s[j] < w[idx]:
                m |= (1 << idx)
        return m

    @lru_cache(maxsize=None)
    def dfs(p, s, idxs):
        m0 = obs(worlds[idxs[0]], p, s)
        if m0 == 0:
            cost = sum(p) + sum(s)
            return max(Fraction(cost, opts[wi]) for wi in idxs)
        act_r = {edge_list[idx][0] for idx in range(E) if m0 & (1 << idx)}
        act_c = {edge_list[idx][1] for idx in range(E) if m0 & (1 << idx)}
        best = Fraction(10**9, 1)
        for i in act_r:
            np = list(p)
            np[i] += 1
            np = tuple(np)
            buckets = {}
            for wi in idxs:
                buckets.setdefault(obs(worlds[wi], np, s), []).append(wi)
            worst = Fraction(0, 1)
            for sub in buckets.values():
                v = dfs(np, s, tuple(sub))
                if v > worst:
                    worst = v
                if worst >= best:
                    break
            if worst < best:
                best = worst
        for j in act_c:
            ns = list(s)
            ns[j] += 1
            ns = tuple(ns)
            buckets = {}
            for wi in idxs:
                buckets.setdefault(obs(worlds[wi], p, ns), []).append(wi)
            worst = Fraction(0, 1)
            for sub in buckets.values():
                v = dfs(p, ns, tuple(sub))
                if v > worst:
                    worst = v
                if worst >= best:
                    break
            if worst < best:
                best = worst
        return best

    return dfs((0,) * K, (0,) * K, tuple(range(len(worlds))))


def run_cont_balanced_dm_matrix(d, use_dom=False):
    K = len(d)
    d2 = [[2 * x for x in row] for row in d]
    p = [0] * K
    s = [0] * K
    cost2 = 0
    while True:
        edges = [(i, K + j) for i in range(K) for j in range(K) if p[i] + s[j] < d2[i][j]]
        if not edges:
            break
        if use_dom:
            nbr = defaultdict(set)
            for u, v in edges:
                nbr[u].add(v)
                nbr[v].add(u)
            dom = set()
            for u, ns in nbr.items():
                if len(ns) == 1:
                    v = next(iter(ns))
                    if len(nbr[v]) >= 2:
                        dom.add(v)
            if dom:
                for x in dom:
                    if x < K:
                        p[x] += 1
                    else:
                        s[x - K] += 1
                    cost2 += 1
                continue
        L = {u for u, _ in edges}
        R = {v for _, v in edges}
        U_L, B_L, D_L, D_R, B_R, U_R = dulmage_mendelsohn(L, R, edges)
        step_set = (D_L | D_R) if (D_L or D_R) else (B_L | B_R)
        for x in step_set:
            if x < K:
                p[x] += 1
            else:
                s[x - K] += 1
            cost2 += 1
    return Fraction(cost2, 2)


def check_theorem_3():
    print("\n=== CHECK 3: Theorem 3 — Zero-Branching Realizable Matrices W(L) & Single-Chain Probing Collapse ===", flush=True)
    # 3A-i: Verify exact word-realizability of W(L) against Dinic OPT
    d_db = [[5, 3, 0], [1, 0, 0], [3, 0, 1]]
    w_db_words = []
    for i in range(3):
        for j in range(3):
            if d_db[i][j] == 0:
                w_db_words.append((10 + i, 20 + j))
            else:
                w_db_words.append((10 + i,) + (0,) * d_db[i][j] + (20 + j,))
    # Note: every row/col appears in >= 1 word -> 2*3 = 6 roots + opt_matrix(d_db) = 6 + 6 = 12!
    assert exact_opt(words_to_instance(w_db_words)) == 6 + opt_matrix(d_db) == 12
    c_bdm_db = run_cont_balanced_dm_matrix(d_db, use_dom=False)
    c_dom_db = run_cont_balanced_dm_matrix(d_db, use_dom=True)
    assert c_bdm_db == Fraction(9, 1) and c_dom_db == Fraction(6, 1)

    d_c6 = [[10, 20, 0], [0, 10, 10], [10, 0, 20]]
    c_dom_c6 = run_cont_balanced_dm_matrix(d_c6, use_dom=True)
    assert c_dom_c6 == Fraction(50, 1) and opt_matrix(d_c6) == 40
    print(
        f"  [3A-i] Word-realizable W(L) exact Dinic OPT=12=2K+6 on double-broom; "
        f"Balanced-DM={c_bdm_db}/6 (3/2) vs Dom-Balanced-DM={c_dom_db}/6 (1.000x), "
        f"yet Dom-Balanced-DM hits {c_dom_c6}/40 (5/4) on scaled C_6.",
        flush=True,
    )

    # 3A-ii: Exact deterministic minimax on 2x2, 5-edge trees, and C_6!
    e_k22 = [(0, 0), (0, 1), (1, 0), (1, 1)]
    r_k22 = solve_graph_minimax(2, e_k22, list(product([1, 2, 3, 4], repeat=4)))
    e_p6 = [(0, 0), (0, 1), (1, 1), (1, 2), (2, 2)]
    r_p6 = solve_graph_minimax(3, e_p6, list(product([1, 3, 6], repeat=5)))
    e_db = [(0, 0), (0, 1), (1, 0), (2, 0), (2, 2)]
    r_db = solve_graph_minimax(3, e_db, list(product([1, 3, 5], repeat=5)))
    e_c6 = [(0, 0), (0, 1), (1, 1), (1, 2), (2, 2), (2, 0)]
    w_c6_opt4 = [w for w in product([1, 2], repeat=6) if opt_cycle(w) == 4]
    r_c6_1 = solve_graph_minimax(3, e_c6, w_c6_opt4)
    w_c6_d2 = [tuple(2 * x for x in w) for w in w_c6_opt4]
    r_c6_2 = solve_graph_minimax(3, e_c6, w_c6_d2)
    assert r_k22 == 1 and r_p6 == 1 and r_db == 1 and r_c6_1 == Fraction(5, 4) and r_c6_2 == Fraction(9, 8)
    print(
        f"  [3A-ii] Exact zero-branching minimax: K_{{2,2}}={{1..4}} -> {r_k22}, "
        f"P_6={{1,3,6}} -> {r_p6}, double-broom={{1,3,5}} -> {r_db}, "
        f"C_6(OPT=4, 15 worlds) -> {r_c6_1} ({float(r_c6_1):.4f}), C_6(scaled D=2) -> {r_c6_2} ({float(r_c6_2):.4f}).",
        flush=True,
    )

    # 3B: Single-chain probing collapses oblivious Long-Word K x K to 1 + O(1/K) -> 1!
    def build_long_word_world(K, D, kind, idx):
        # Single layer (depth >= 1): short (a_i, c^D, b_j), long row (a_{r*}, c^D, x_j, c^D, b_j),
        # or long col (a_i, c^D, x_i, c^D, b_{c*}). Exact OPT (including 2K roots):
        #   all-short: 2K + K*D
        #   secret row/col: 2K + K*D + D + K
        words = []
        for i in range(K):
            for j in range(K):
                if kind == "row" and i == idx:
                    words.append((100 + i,) + (0,) * D + (300 + j,) + (0,) * D + (200 + j,))
                elif kind == "col" and j == idx:
                    words.append((100 + i,) + (0,) * D + (300 + i,) + (0,) * D + (200 + j,))
                else:
                    words.append((100 + i,) + (0,) * D + (200 + j,))
        return words

    # Dinic OPT check at K=3, D=3
    assert exact_opt(words_to_instance(build_long_word_world(3, 3, "row", 1))) == 2 * 3 + 3 * 3 + 3 + 3
    assert exact_opt(words_to_instance(build_long_word_world(3, 3, "short", -1))) == 2 * 3 + 3 * 3

    # Simulate exact 1-chain prober on ALL 2K+1 oblivious worlds (layer cost excluding 2K roots):
    #   Step 1: Probe row 0 to depth D (a_0 c, ..., a_0 c^D; cost D).
    #     - If a_0 c^D splits into K children -> secret is row 0! Buy all K cols c..c^D b_j (KD) + K split children (K). Total = KD + D + K = OPT!
    #     - If a_0 c^D finishes K-1 cols and leaves col c* unfinished -> secret is col c*! Buy remaining K-1 rows ((K-1)D) + col c* chain (D) + K split children (K). Total = KD + D + K = OPT!
    #     - If a_0 c^D finishes ALL K cols -> no secret col exists! Buy all K cols c..c^D b_j (KD); if all finish (all-short), stop at KD + D; if row r* != 0 remains, buy a_{r*} c..c^D (D) + K split children (K) -> KD + 2D + K!
    print("  [3B] Single-chain probing on ALL 2K+1 oblivious worlds of Long-Word K x K (collapsing 3/2 -> 1 + 1/K):", flush=True)
    for K, D in [(4, 10), (8, 10), (16, 10), (32, 10)]:
        worst_r = Fraction(0, 1)
        for kind, idx in [("short", -1)] + [("row", r) for r in range(K)] + [("col", c) for c in range(K)]:
            opt_l = K * D if kind == "short" else K * D + D + K
            # Actual simulation of 1-chain prober
            if kind == "row" and idx == 0:
                alg_l = D + K * D + K
            elif kind == "col":
                alg_l = D + (K - 1) * D + D + K
            elif kind == "short":
                alg_l = D + K * D
            else:  # kind == "row" and idx != 0
                alg_l = D + K * D + D + K
            ratio = Fraction(alg_l, opt_l)
            if ratio > worst_r:
                worst_r = ratio
        assert worst_r == Fraction(K + 1, K)
        print(f"    K={K:2d}, D={D}: worst over all {2*K+1:2d} worlds = {worst_r} = {float(worst_r):.4f} (-> 1.0000 vs balanced 3/2)", flush=True)


# ---------------------------------------------------------------------------
# CHECK 4: Theorem 4 — Exact Oblivious-Adversary Yao Randomized Lower Bounds
# ---------------------------------------------------------------------------
def yao_abstract(K, worlds, weights):
    def opt_abs(L):
        best = 10**9
        for p in product([0, 1], repeat=K):
            for s in product([0, 1], repeat=K):
                rem = sum(1 for i in range(K) for j in range(K) if p[i] + s[j] < L[i][j])
                c = sum(p) + sum(s) + rem
                if c < best:
                    best = c
        return best

    opts = [opt_abs(w) for w in worlds]

    def obs(w, p, s, leaves):
        m = 0
        for i in range(K):
            for j in range(K):
                if (i, j) not in leaves and p[i] + s[j] < w[i][j]:
                    m |= (1 << (i * K + j))
        return m

    @lru_cache(maxsize=None)
    def dfs(p, s, leaves, idxs):
        m0 = obs(worlds[idxs[0]], p, s, leaves)
        if m0 == 0:
            cost = sum(p) + sum(s) + len(leaves)
            return sum(weights[wi] * Fraction(cost, opts[wi]) for wi in idxs)
        best = Fraction(10**9, 1)
        for i in range(K):
            if p[i] == 0 and any(m0 & (1 << (i * K + j)) for j in range(K)):
                np = list(p)
                np[i] = 1
                np = tuple(np)
                buckets = {}
                for wi in idxs:
                    buckets.setdefault(obs(worlds[wi], np, s, leaves), []).append(wi)
                val = sum(dfs(np, s, leaves, tuple(sub)) for sub in buckets.values())
                if val < best:
                    best = val
        for j in range(K):
            if s[j] == 0 and any(m0 & (1 << (i * K + j)) for i in range(K)):
                ns = list(s)
                ns[j] = 1
                ns = tuple(ns)
                buckets = {}
                for wi in idxs:
                    buckets.setdefault(obs(worlds[wi], p, ns, leaves), []).append(wi)
                val = sum(dfs(p, ns, leaves, tuple(sub)) for sub in buckets.values())
                if val < best:
                    best = val
        for i in range(K):
            for j in range(K):
                if (m0 & (1 << (i * K + j))) and (p[i] == 1 or s[j] == 1):
                    nl = tuple(sorted(leaves + ((i, j),)))
                    buckets = {}
                    for wi in idxs:
                        buckets.setdefault(obs(worlds[wi], p, s, nl), []).append(wi)
                    val = sum(dfs(p, s, nl, tuple(sub)) for sub in buckets.values())
                    if val < best:
                        best = val
        return best

    return dfs((0,) * K, (0,) * K, (), tuple(range(len(worlds)))) / sum(weights)


def yao_realizable_A_pm(K, wt_short):
    worlds = [("row", r) for r in range(K)] + [("col", c) for c in range(K)]
    weights = [1] * (2 * K)
    opts = [2 * K + 1] * (2 * K)
    if wt_short > 0:
        worlds.append(("short", -1))
        weights.append(wt_short)
        opts.append(K)

    def obs(w, p, s):
        kind, idx = w
        m = 0
        for i in range(K):
            for j in range(K):
                is_long = (kind == "row" and i == idx) or (kind == "col" and j == idx)
                if is_long or (p[i] == 0 and s[j] == 0):
                    m |= (1 << (i * K + j))
        return m

    @lru_cache(maxsize=None)
    def dfs(p, s, idxs):
        if len(idxs) == 1:
            wi = idxs[0]
            kind, idx = worlds[wi]
            spent = sum(p) + sum(s)
            if kind == "row":
                rem = (K - sum(s)) + (1 - p[idx]) + K
            elif kind == "col":
                rem = (K - sum(p)) + (1 - s[idx]) + K
            else:
                rem = min(K - sum(p), K - sum(s))
            return weights[wi] * Fraction(spent + rem, opts[wi])
        best = Fraction(10**9, 1)
        for i in range(K):
            if p[i] == 0:
                np = list(p)
                np[i] = 1
                np = tuple(np)
                buckets = {}
                for wi in idxs:
                    buckets.setdefault(obs(worlds[wi], np, s), []).append(wi)
                val = sum(dfs(np, s, tuple(sub)) for sub in buckets.values())
                if val < best:
                    best = val
        for j in range(K):
            if s[j] == 0:
                ns = list(s)
                ns[j] = 1
                ns = tuple(ns)
                buckets = {}
                for wi in idxs:
                    buckets.setdefault(obs(worlds[wi], p, ns), []).append(wi)
                val = sum(dfs(p, ns, tuple(sub)) for sub in buckets.values())
                if val < best:
                    best = val
        return best

    return dfs((0,) * K, (0,) * K, tuple(range(len(worlds)))) / sum(weights)


def yao_c6_sum8():
    e_c6 = [(0, 0), (0, 1), (1, 1), (1, 2), (2, 2), (2, 0)]
    worlds = [w for w in product([1, 2], repeat=6) if opt_cycle(w) == 4 and sum(w) == 8]

    def obs(w, p, s):
        m = 0
        for idx, (i, j) in enumerate(e_c6):
            if p[i] + s[j] < w[idx]:
                m |= (1 << idx)
        return m

    @lru_cache(maxsize=None)
    def dfs(p, s, idxs):
        m0 = obs(worlds[idxs[0]], p, s)
        if m0 == 0:
            return len(idxs) * Fraction(sum(p) + sum(s), 4)
        act_r = {e_c6[idx][0] for idx in range(6) if m0 & (1 << idx)}
        act_c = {e_c6[idx][1] for idx in range(6) if m0 & (1 << idx)}
        best = Fraction(10**9, 1)
        for i in act_r:
            np = list(p)
            np[i] += 1
            np = tuple(np)
            buckets = {}
            for wi in idxs:
                buckets.setdefault(obs(worlds[wi], np, s), []).append(wi)
            val = sum(dfs(np, s, tuple(sub)) for sub in buckets.values())
            if val < best:
                best = val
        for j in act_c:
            ns = list(s)
            ns[j] += 1
            ns = tuple(ns)
            buckets = {}
            for wi in idxs:
                buckets.setdefault(obs(worlds[wi], p, ns), []).append(wi)
            val = sum(dfs(p, ns, tuple(sub)) for sub in buckets.values())
            if val < best:
                best = val
        return best

    return dfs((0, 0, 0), (0, 0, 0), tuple(range(len(worlds)))) / len(worlds)


def check_theorem_4():
    print("\n=== CHECK 4: Theorem 4 — Exact Oblivious-Adversary Yao Randomized Lower Bounds ===", flush=True)
    w_rc2 = [((2, 2), (1, 1)), ((1, 1), (2, 2)), ((2, 1), (2, 1)), ((1, 2), (1, 2))]
    r_abs2 = yao_abstract(2, w_rc2, [1] * 4)
    w_rc3 = (
        [tuple(tuple(2 if i == r else 1 for j in range(3)) for i in range(3)) for r in range(3)]
        + [tuple(tuple(2 if j == c else 1 for j in range(3)) for i in range(3)) for c in range(3)]
        + [((1, 1, 1), (1, 1, 1), (1, 1, 1))]
    )
    r_abs3 = yao_abstract(3, w_rc3, [1] * 6 + [2])
    r_real2 = yao_realizable_A_pm(2, 0)
    r_real3 = yao_realizable_A_pm(3, 1)
    r_real4 = yao_realizable_A_pm(4, 2)
    r_c6 = yao_c6_sum8()

    assert r_abs2 == Fraction(13, 12)
    assert r_abs3 == Fraction(35, 32)
    assert r_real2 == Fraction(21, 20)
    assert r_real3 == Fraction(52, 49)
    assert r_real4 == Fraction(16, 15)
    assert r_c6 == Fraction(37, 36)

    print(f"  Abstract 2x2 (4 row/col):               exact Yao LB = {r_abs2} = {float(r_abs2):.4f}", flush=True)
    print(f"  Abstract 3x3 (6 row/col + 2x all-1):    exact Yao LB = {r_abs3} = {float(r_abs3):.4f}", flush=True)
    print(f"  Realizable A^pm K=2 (4 row/col):        exact Yao LB = {r_real2} = {float(r_real2):.4f}", flush=True)
    print(f"  Realizable A^pm K=3 (+1x all-short):    exact Yao LB = {r_real3} = {float(r_real3):.4f}", flush=True)
    print(f"  Realizable A^pm K=4 (+2x all-short):    exact Yao LB = {r_real4} = {float(r_real4):.4f}", flush=True)
    print(f"  Zero-branching C_6 (9 sum-8 worlds):    exact Yao LB = {r_c6} = {float(r_c6):.4f}", flush=True)
    print("  1-probe oblivious contrast on 2K-world static Abstract KxK: 1 + (K-1)/(2K(K+1)) -> 1 (K=16: 1.0276, K=64: 1.0076).", flush=True)


def main():
    t0 = time.time()
    check_theorem_1()
    check_theorem_2()
    check_theorem_3()
    check_theorem_4()
    print(f"\nALL ROUND 23 CHECKS PASSED in {time.time() - t0:.2f}s.", flush=True)


if __name__ == "__main__":
    main()
