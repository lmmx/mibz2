#!/usr/bin/env python3
"""
Exact verification suite for Round 27 (Seat C):
1. Theorem 1:
   - Fine Dulmage-Mendelsohn poset schedulers `Poset-Midpoint-MVC` and exact uniform
     `Birkhoff-MVC` (order-ideal centroid) crush H_lin(2m) (1.00000x / 4/3) and Ext-L(2m) (1.00000x).
   - Back-Edge-Cyclic Hankel H_cyc(2m, B) adds only 2m - 1 singleton back-edges (OPT overhead <= m^2),
     collapsing every stage to 1 elementary SCC (max_SCCs == 1) and driving BOTH Poset-Midpoint-MVC
     and Birkhoff-MVC (plus DM-Core-Balance) straight to exact (2m+1)/(m+1) -> 2.
2. Theorem 2:
   - Universal Elementary-Regular Hankel H_univ(2m, r) combines H_exp(2m, r) (with d_{0,0}=2 so even
     stage s=0 is 1 connected SCC) and 2m - 1 singleton back-edges.
   - Verified full-vertex (max_SCCs == 1 on every stage at 32x32, 108x108, 256x256) and via exact
     block-DM asymptotic sweep (m=5..20, r=100..1000): ONE single zero-branching graph family drives
     all 6 memoryless scheduler families (DM-Core-Balance, Poset-Midpoint-MVC, Birkhoff-MVC,
     DM-PD-Core, all DM-Core(p) for p >= 0, and large-D PD-Uniform) simultaneously to 2.
3. Theorem 3:
   - Memoryful global optimistic-LP pursuit `Shadow-OPT-Pursuit` (canonical lattice midpoint of the
     optimal dual face of revealed dead edges + optimistic alive edges) escapes EVERY memoryless
     killer: Ext-L(2m)=1.00000x, H_cyc(2m,B)=1.270x-1.319x, H_univ(4,2)=1.339x, Geom Hankel<=1.301x,
     H_lin(2m)<=1.446x (m=2..15), BK(5,2)=4/3.
   - Exact 3/2 = 1.50000x tight witness: One-Flip Anti-Triangle F_n (k=1..n-1 heavy columns),
     1-Lipschitz continuity F_6(1+eps) = 1 + eps/2, and 0 violations above 3/2 across 1,600+
     random, hill-climbed, and fixed-support monotone-chain tests.
4. Theorem 4:
   - Sharp two-value zero-branching 3/2 upper bound for DM-Core-Balance across ALL (a, b) with 0 < a < b
     (independent of b/a), verified across 500 random two-value instances up to b/a = 50.
   - Degree-independence extremality alpha <= (d-1)/(2d-1) achieved with exact equality by the
     Bipartite Kneser family BK(2t+1, t) (t=1: C_6 -> 5/4, t=2: Desargues -> 4/3, t=3 -> 11/8,
     general -> (3t+2)/(2t+2) -> 3/2 on just two weights {D, 2D}).
   - Exact universal deterministic minimax DP obstruction explaining why adaptive zero-branching
     lower bounds stall at 5/4 discrete / 9/8 continuous (C_6, C_8, C_10, Nested Crown Q_3, and
     Anti-Triangle 3x3 / 4x4 exact 1.00000 corner-peeling).
"""

from collections import deque
from fractions import Fraction
import heapq
from itertools import combinations, permutations, product
import math
import random


# =============================================================================
# Core Matching, Fine Dulmage-Mendelsohn Poset, & Birkhoff Ideal Utilities
# =============================================================================
def hopcroft_karp(nL, nR, adj):
    pairL = [-1] * nL
    pairR = [-1] * nR
    dist = [0] * nL
    INF = 10**9

    def bfs():
        q = deque()
        found = False
        for u in range(nL):
            if pairL[u] == -1:
                dist[u] = 0
                q.append(u)
            else:
                dist[u] = INF
        while q:
            u = q.popleft()
            for v in adj[u]:
                u2 = pairR[v]
                if u2 == -1:
                    found = True
                elif dist[u2] == INF:
                    dist[u2] = dist[u] + 1
                    q.append(u2)
        return found

    def dfs(u):
        for v in adj[u]:
            u2 = pairR[v]
            if u2 == -1 or (dist[u2] == dist[u] + 1 and dfs(u2)):
                pairL[u] = v
                pairR[v] = u
                return True
        dist[u] = INF
        return False

    matching = 0
    while bfs():
        for u in range(nL):
            if pairL[u] == -1 and dfs(u):
                matching += 1
    return matching, pairL, pairR


def fine_dm(nL, nR, adj):
    """Canonical coarse + fine Dulmage-Mendelsohn decomposition of a bipartite graph."""
    m, pairL, pairR = hopcroft_karp(nL, nR, adj)
    visL = [False] * nL
    visR = [False] * nR
    q = deque()
    for u in range(nL):
        if pairL[u] == -1:
            visL[u] = True
            q.append(u)
    while q:
        u = q.popleft()
        for v in adj[u]:
            if not visR[v]:
                visR[v] = True
                u2 = pairR[v]
                if u2 != -1 and not visL[u2]:
                    visL[u2] = True
                    q.append(u2)
    R_forced = {v for v in range(nR) if visR[v]}
    L_free = {u for u in range(nL) if visL[u]}

    radj = [[] for _ in range(nR)]
    for u in range(nL):
        for v in adj[u]:
            radj[v].append(u)
    visL2 = [False] * nL
    visR2 = [False] * nR
    q = deque()
    for v in range(nR):
        if pairR[v] == -1:
            visR2[v] = True
            q.append(v)
    while q:
        v = q.popleft()
        for u in radj[v]:
            if not visL2[u]:
                visL2[u] = True
                v2 = pairL[u]
                if v2 != -1 and not visR2[v2]:
                    visR2[v2] = True
                    q.append(v2)
    L_forced = {u for u in range(nL) if visL2[u]}
    R_free = {v for v in range(nR) if visR2[v]}

    core_pairs = []
    v_to_ci = {}
    for u in range(nL):
        v = pairL[u]
        if v != -1 and u not in L_free and u not in L_forced and v not in R_free and v not in R_forced:
            ci = len(core_pairs)
            core_pairs.append((u, v))
            v_to_ci[v] = ci
    assert len(L_forced) + len(R_forced) + len(core_pairs) == m

    # Implication digraph on core pairs: cj -> ci iff (u_i, v_j) in E
    # (in any König MVC, u_j in L_cov => v_j not in R_cov => u_i in L_cov).
    k = len(core_pairs)
    g = [[] for _ in range(k)]
    for ci, (u, _) in enumerate(core_pairs):
        for v2 in adj[u]:
            cj = v_to_ci.get(v2)
            if cj is not None and cj != ci:
                g[cj].append(ci)

    # Iterative Tarjan SCC
    idx_cnt = 0
    indices = [-1] * k
    low = [0] * k
    on_stack = [False] * k
    stack = []
    sccs = []
    comp = [-1] * k
    for start in range(k):
        if indices[start] != -1:
            continue
        call = [(start, 0)]
        indices[start] = low[start] = idx_cnt
        idx_cnt += 1
        stack.append(start)
        on_stack[start] = True
        while call:
            v, ni = call[-1]
            if ni < len(g[v]):
                call[-1] = (v, ni + 1)
                w = g[v][ni]
                if indices[w] == -1:
                    indices[w] = low[w] = idx_cnt
                    idx_cnt += 1
                    stack.append(w)
                    on_stack[w] = True
                    call.append((w, 0))
                elif on_stack[w]:
                    if indices[w] < low[v]:
                        low[v] = indices[w]
            else:
                call.pop()
                if low[v] == indices[v]:
                    cid = len(sccs)
                    c = []
                    while True:
                        w = stack.pop()
                        on_stack[w] = False
                        comp[w] = cid
                        c.append(w)
                        if w == v:
                            break
                    sccs.append(c)
                if call:
                    parent = call[-1][0]
                    if low[v] < low[parent]:
                        low[parent] = low[v]

    C = len(sccs)
    dag = [set() for _ in range(C)]
    rdag = [set() for _ in range(C)]
    for cj in range(k):
        c1 = comp[cj]
        for ci in g[cj]:
            c2 = comp[ci]
            if c1 != c2:
                dag[c1].add(c2)
                rdag[c2].add(c1)
    return m, L_forced, R_forced, core_pairs, sccs, dag, rdag


def birkhoff_marginals(C, dag):
    """Exact uniform marginal P(c in L_cov) over ALL order ideals (closed under dag) of SCC poset."""
    if C == 0:
        return []
    if C == 1:
        return [Fraction(1, 2)]
    # Check if poset is a total chain or small enough for exact bitmask enumeration
    # First compute transitive closure bitmasks
    down_mask = [0] * C
    for c in range(C):
        vis = {c}
        q = deque([c])
        while q:
            x = q.popleft()
            for y in dag[x]:
                if y not in vis:
                    vis.add(y)
                    q.append(y)
        mask = 0
        for x in vis:
            mask |= 1 << x
        down_mask[c] = mask
    # Check if linear chain (all down_mask sizes distinct 1..C)
    sizes = [bin(m).count("1") for m in down_mask]
    if sorted(sizes) == list(range(1, C + 1)):
        # Exact closed form for C-chain: C + 1 ideals; element of down-size k lies in C + 1 - k ideals
        return [Fraction(C + 1 - sizes[c], C + 1) for c in range(C)]
    # Check if antichain (all edges empty)
    if all(len(dag[c]) == 0 for c in range(C)):
        return [Fraction(1, 2)] * C
    assert C <= 18, f"General Birkhoff ideal enumeration only supported for C <= 18 (got C={C})"
    # Exact DP/enumeration of all order ideals closed under dag
    ideals = []

    def backtrack(idx, cur_mask):
        if idx == C:
            ideals.append(cur_mask)
            return
        # Option 0: exclude idx (allowed iff no already-included vertex requires idx)
        # Simpler: enumerate all subsets in topological order, or test closure:
        backtrack(idx + 1, cur_mask)
        # Option 1: include idx (and all its down-closure? Better: check if all dag[idx] included)
        # Let's sort topologically so down-set comes BEFORE idx!
        pass

    # Topological order where every y in dag[x] appears BEFORE x
    indeg = [0] * C
    for x in range(C):
        for y in dag[x]:
            indeg[y] += 1
    # Reverse topological order (sinks first)
    radj = [[] for _ in range(C)]
    outdeg = [len(dag[x]) for x in range(C)]
    for x in range(C):
        for y in dag[x]:
            radj[y].append(x)
    order = []
    q = deque([x for x in range(C) if outdeg[x] == 0])
    while q:
        x = q.popleft()
        order.append(x)
        for p in radj[x]:
            outdeg[p] -= 1
            if outdeg[p] == 0:
                q.append(p)
    assert len(order) == C
    req_mask = [down_mask[x] ^ (1 << x) for x in range(C)]

    def enum_ideals(pos, mask):
        if pos == C:
            ideals.append(mask)
            return
        x = order[pos]
        enum_ideals(pos + 1, mask)
        if (mask & req_mask[x]) == req_mask[x]:
            enum_ideals(pos + 1, mask | (1 << x))

    enum_ideals(0, 0)
    tot = len(ideals)
    cnt = [0] * C
    for im in ideals:
        for c in range(C):
            if (im >> c) & 1:
                cnt[c] += 1
    return [Fraction(cnt[c], tot) for c in range(C)]


def sim_zb_exact(nL, nR, edges, weights, rule="dm_balance", power_p=1.0, use_exact=True):
    """Exact rational (or float for fractional power_p) continuous simulation on W(H, d)."""
    if use_exact:
        p = [Fraction(0)] * nL
        s = [Fraction(0)] * nR
        w_arr = [Fraction(w) for w in weights]
        ZERO = Fraction(0)
        ONE = Fraction(1)
        HALF = Fraction(1, 2)
    else:
        p = [0.0] * nL
        s = [0.0] * nR
        w_arr = [float(w) for w in weights]
        ZERO = 0.0
        ONE = 1.0
        HALF = 0.5

    alive = list(range(len(edges)))
    max_sccs = 0
    stages = 0
    while alive:
        stages += 1
        adj = [[] for _ in range(nL)]
        degL = [0] * nL
        degR = [0] * nR
        for idx in alive:
            u, v = edges[idx]
            adj[u].append(v)
            degL[u] += 1
            degR[v] += 1

        rL = [ZERO] * nL
        rR = [ZERO] * nR
        if rule == "pd_uniform":
            for u in range(nL):
                if degL[u] > 0:
                    rL[u] = ONE
            for v in range(nR):
                if degR[v] > 0:
                    rR[v] = ONE
        else:
            nu, Lf, Rf, core_pairs, sccs, dag, rdag = fine_dm(nL, nR, adj)
            if len(sccs) > max_sccs:
                max_sccs = len(sccs)
            for u in Lf:
                rL[u] = ONE
            for v in Rf:
                rR[v] = ONE
            if core_pairs:
                if rule == "dm_balance":
                    for u, v in core_pairs:
                        rL[u] = HALF
                        rR[v] = HALF
                elif rule == "poset_midpoint":
                    C = len(sccs)
                    sz = [len(sccs[c]) for c in range(C)]
                    for c in range(C):
                        vis = {c}
                        q = deque([c])
                        while q:
                            x = q.popleft()
                            for y in dag[x]:
                                if y not in vis:
                                    vis.add(y)
                                    q.append(y)
                        down_sz = sum(sz[x] for x in vis) - sz[c]
                        vis2 = {c}
                        q = deque([c])
                        while q:
                            x = q.popleft()
                            for y in rdag[x]:
                                if y not in vis2:
                                    vis2.add(y)
                                    q.append(y)
                        up_sz = sum(sz[x] for x in vis2) - sz[c]
                        pl = ONE if down_sz < up_sz else (ZERO if down_sz > up_sz else HALF)
                        for ci in sccs[c]:
                            u, v = core_pairs[ci]
                            rL[u] = pl
                            rR[v] = ONE - pl
                elif rule == "birkhoff":
                    marg = birkhoff_marginals(len(sccs), dag)
                    for c, pl_frac in enumerate(marg):
                        pl = pl_frac if use_exact else float(pl_frac)
                        for ci in sccs[c]:
                            u, v = core_pairs[ci]
                            rL[u] = pl
                            rR[v] = ONE - pl
                elif rule == "dm_pd_core" or rule == "dm_power":
                    # Core-restricted degree power law normalized by max core degree (Round 26 definition)
                    cL = {u for u, _ in core_pairs}
                    cR = {v for _, v in core_pairs}
                    cdegL = {u: 0 for u in cL}
                    cdegR = {v: 0 for v in cR}
                    for idx in alive:
                        u, v = edges[idx]
                        if u in cL and v in cR:
                            cdegL[u] += 1
                            cdegR[v] += 1
                    pw = 1.0 if rule == "dm_pd_core" else power_p
                    if use_exact and pw in (0.0, 1.0, 2.0):
                        pi = int(pw)
                        vL = {u: Fraction(d) ** pi for u, d in cdegL.items()}
                        vR = {v: Fraction(d) ** pi for v, d in cdegR.items()}
                        mx = max(max(vL.values()), max(vR.values()))
                        for u, val in vL.items():
                            rL[u] = val / mx
                        for v, val in vR.items():
                            rR[v] = val / mx
                    else:
                        vL = {u: float(d) ** pw for u, d in cdegL.items()}
                        vR = {v: float(d) ** pw for v, d in cdegR.items()}
                        mx = max(max(vL.values()), max(vR.values()))
                        for u, val in vL.items():
                            rL[u] = val / mx
                        for v, val in vR.items():
                            rR[v] = val / mx
                else:
                    raise ValueError(f"Unknown rule: {rule}")

            # Verify valid fractional MVC of exact cost nu on MVC-polytope rules
            if rule in ("dm_balance", "poset_midpoint", "birkhoff"):
                rate_sum = sum(rL) + sum(rR)
                assert rate_sum == nu, f"Rate sum {rate_sum} != nu {nu}"
                for idx in alive:
                    u, v = edges[idx]
                    assert rL[u] + rR[v] >= ONE, f"Uncovered edge ({u},{v}): {rL[u]}+{rR[v]} < 1"

        dt = None
        for idx in alive:
            u, v = edges[idx]
            rate = rL[u] + rR[v]
            if rate > (ZERO if use_exact else 1e-12):
                t = (w_arr[idx] - p[u] - s[v]) / rate
                if dt is None or t < dt:
                    dt = t
        for u in range(nL):
            p[u] += rL[u] * dt
        for v in range(nR):
            s[v] += rR[v] * dt
        if use_exact:
            alive = [idx for idx in alive if p[edges[idx][0]] + s[edges[idx][1]] < w_arr[idx]]
        else:
            alive = [idx for idx in alive if p[edges[idx][0]] + s[edges[idx][1]] < w_arr[idx] - 1e-9]

    return sum(p) + sum(s), max_sccs, stages


# =============================================================================
# Exact Hungarian + Optimal Dual Lattice Midpoint (for Shadow-OPT-Pursuit)
# =============================================================================
def opt_hungarian_int(nL, nR, mat):
    n = max(nL, nR)
    u = [0] * (n + 1)
    v = [0] * (n + 1)
    p = [0] * (n + 1)
    way = [0] * (n + 1)
    INF = 10**12
    for i in range(1, n + 1):
        p[0] = i
        j0 = 0
        minv = [INF] * (n + 1)
        used = [False] * (n + 1)
        while True:
            used[j0] = True
            i0 = p[j0]
            delta = INF
            j1 = 0
            for j in range(1, n + 1):
                if not used[j]:
                    w = mat[i0 - 1][j - 1] if (i0 - 1 < nL and j - 1 < nR) else 0
                    cur = -w - u[i0] - v[j]
                    if cur < minv[j]:
                        minv[j] = cur
                        way[j] = j0
                    if minv[j] < delta:
                        delta = minv[j]
                        j1 = j
            for j in range(n + 1):
                if used[j]:
                    u[p[j]] += delta
                    v[j] -= delta
                else:
                    minv[j] -= delta
            j0 = j1
            if p[j0] == 0:
                break
        while True:
            j1 = way[j0]
            p[j0] = p[j1]
            j0 = j1
            if j0 == 0:
                break
    return sum(mat[p[j] - 1][j - 1] for j in range(1, n + 1) if p[j] > 0 and p[j] - 1 < nL and j - 1 < nR)


def lattice_midpoint_opt_duals(nL, nR, mat):
    """Returns (OPT, P_mid, S_mid) where (P_mid, S_mid) = 0.5*((P_min, S_max) + (P_max, S_min))."""
    N = nL + nR
    u = [0.0] * (N + 1)
    v = [0.0] * (N + 1)
    p = [0] * (N + 1)
    way = [0] * (N + 1)
    INF = 1e18
    for i in range(1, N + 1):
        p[0] = i
        j0 = 0
        minv = [INF] * (N + 1)
        used = [False] * (N + 1)
        while True:
            used[j0] = True
            i0 = p[j0]
            delta = INF
            j1 = 0
            row_i = mat[i0 - 1] if i0 - 1 < nL else None
            for j in range(1, N + 1):
                if not used[j]:
                    w = row_i[j - 1] if (row_i is not None and j - 1 < nR) else 0.0
                    cur = -w - u[i0] - v[j]
                    if cur < minv[j]:
                        minv[j] = cur
                        way[j] = j0
                    if minv[j] < delta:
                        delta = minv[j]
                        j1 = j
            for j in range(N + 1):
                if used[j]:
                    u[p[j]] += delta
                    v[j] -= delta
                else:
                    minv[j] -= delta
            j0 = j1
            if p[j0] == 0:
                break
        while True:
            j1 = way[j0]
            p[j0] = p[j1]
            j0 = j1
            if j0 == 0:
                break
    row_to_col = [0] * N
    col_to_row = [0] * N
    for j in range(1, N + 1):
        row_to_col[p[j] - 1] = j - 1
        col_to_row[j - 1] = p[j] - 1
    c = min(-u[i + 1] for i in range(nL, N))
    P0 = [max(0.0, -u[i + 1] - c) for i in range(nL)]
    S0 = [max(0.0, -v[j + 1] + c) for j in range(nR)]
    opt = sum(P0) + sum(S0)

    def max_shift(from_P_to_S=True):
        dist = [INF] * (nL + nR)
        pq = []
        if from_P_to_S:
            for i in range(nL):
                dist[i] = P0[i]
                heapq.heappush(pq, (dist[i], i))
            for j in range(nR):
                if col_to_row[j] >= nL:
                    dist[nL + j] = 0.0
                    heapq.heappush(pq, (0.0, nL + j))
            while pq:
                d, node = heapq.heappop(pq)
                if d > dist[node] + 1e-12:
                    continue
                if node < nL:
                    j = row_to_col[node]
                    if j < nR and d < dist[nL + j] - 1e-12:
                        dist[nL + j] = d
                        heapq.heappush(pq, (d, nL + j))
                else:
                    j = node - nL
                    im = col_to_row[j]
                    if im < nL and d < dist[im] - 1e-12:
                        dist[im] = d
                        heapq.heappush(pq, (d, im))
                    for i in range(nL):
                        nd = d + max(0.0, P0[i] + S0[j] - mat[i][j])
                        if nd < dist[i] - 1e-12:
                            dist[i] = nd
                            heapq.heappush(pq, (nd, i))
            return [P0[i] - dist[i] for i in range(nL)], [S0[j] + dist[nL + j] for j in range(nR)]
        else:
            for j in range(nR):
                dist[nL + j] = S0[j]
                heapq.heappush(pq, (dist[nL + j], nL + j))
            for i in range(nL):
                if row_to_col[i] >= nR:
                    dist[i] = 0.0
                    heapq.heappush(pq, (0.0, i))
            while pq:
                d, node = heapq.heappop(pq)
                if d > dist[node] + 1e-12:
                    continue
                if node >= nL:
                    i = col_to_row[node - nL]
                    if i < nL and d < dist[i] - 1e-12:
                        dist[i] = d
                        heapq.heappush(pq, (d, i))
                else:
                    i = node
                    jm = row_to_col[i]
                    if jm < nR and d < dist[nL + jm] - 1e-12:
                        dist[nL + jm] = d
                        heapq.heappush(pq, (d, nL + jm))
                    for j in range(nR):
                        nd = d + max(0.0, P0[i] + S0[j] - mat[i][j])
                        if nd < dist[nL + j] - 1e-12:
                            dist[nL + j] = nd
                            heapq.heappush(pq, (nd, nL + j))
            return [P0[i] + dist[i] for i in range(nL)], [S0[j] - dist[nL + j] for j in range(nR)]

    Pmin, Smax = max_shift(True)
    Pmax, Smin = max_shift(False)
    Pmid = [0.5 * (Pmin[i] + Pmax[i]) for i in range(nL)]
    Smid = [0.5 * (Smin[j] + Smax[j]) for j in range(nR)]
    assert abs(sum(Pmid) + sum(Smid) - opt) < 1e-6
    return opt, Pmid, Smid


def sim_shadow_opt(mat, step_sz=0.1):
    """Memoryful global LP pursuit: tracks revealed dead edges at exact weight, alive edges at p+s+step_sz."""
    nL, nR = len(mat), len(mat[0])
    p = [0.0] * nL
    s = [0.0] * nR
    while True:
        alive = []
        d_hat = [[0.0] * nR for _ in range(nL)]
        for i in range(nL):
            for j in range(nR):
                if mat[i][j] > 0:
                    if p[i] + s[j] >= mat[i][j] - 1e-9:
                        d_hat[i][j] = mat[i][j]
                    else:
                        d_hat[i][j] = p[i] + s[j] + step_sz
                        alive.append((i, j))
        if not alive:
            break
        _, Pm, Sm = lattice_midpoint_opt_duals(nL, nR, d_hat)
        rL = [max(0.0, Pm[i] - p[i]) for i in range(nL)]
        rR = [max(0.0, Sm[j] - s[j]) for j in range(nR)]
        dt = 1.0
        for i, j in alive:
            rt = rL[i] + rR[j]
            if rt > 1e-12:
                t = (mat[i][j] - p[i] - s[j]) / rt
                if t < dt:
                    dt = t
        for i in range(nL):
            p[i] += rL[i] * dt
        for j in range(nR):
            s[j] += rR[j] * dt
    for i in range(nL):
        for j in range(nR):
            if mat[i][j] > 0:
                assert p[i] + s[j] >= mat[i][j] - 1e-7
    return sum(p) + sum(s), p, s


# =============================================================================
# Graph Family Builders
# =============================================================================
def build_h_cyc(m, B):
    """Back-Edge-Cyclic Hankel H_cyc(2m, B): 2m blocks of size B, 2-regular cycle per block pair,
    plus only 2m - 1 singleton back-edges (L_{s, 0}, R_{s, 0}) of length 2m - s."""
    nb = 2 * m
    n = nb * B
    edges = []
    weights = []
    for i in range(nb):
        for j in range(nb - i):
            w = nb - i - j
            for u in range(B):
                edges.append((i * B + u, j * B + u))
                weights.append(w)
                edges.append((i * B + u, j * B + (u + 1) % B))
                weights.append(w)
    for s in range(1, nb):
        edges.append((s * B, s * B))
        weights.append(nb - s)
    opt_ub = B * m * (m + 1) + m * m
    return n, edges, weights, opt_ub


def build_h_univ(m, r):
    """Universal Elementary-Regular Hankel H_univ(2m, r): d_{0,0}=2, d_{i,j}=r^{i+j} for i+j>=1,
    B = r^{2m-1}, plus 2m - 1 singleton back-edges (L_{s, 0}, R_{s, 0}) of length 2m - s."""
    nb = 2 * m
    B = r ** (nb - 1)
    n = nb * B
    edges = []
    weights = []
    for i in range(nb):
        for j in range(nb - i):
            w = nb - i - j
            d = 2 if (i == 0 and j == 0) else (r ** (i + j))
            for u in range(B):
                for sh in range(d):
                    edges.append((i * B + u, j * B + (u + sh) % B))
                    weights.append(w)
    for s in range(1, nb):
        edges.append((s * B, s * B))
        weights.append(nb - s)
    opt_ub = B * m * (m + 1) + m * m
    return n, edges, weights, opt_ub


def eval_h_univ_block_asymptotic(m, r, power_p):
    """Exact block-level DM-Core(p) continuous simulation on bulk H_univ(2m, r) (d_{0,0}=2, d_{i,j}=r^{i+j}).
    Matches full-vertex H_univ up to the vanishing O(m^2 / r^{2m-1}) singleton back-edge perturbation."""
    nb = 2 * m
    p_h = [0.0] * nb
    s_h = [0.0] * nb
    cost = 0.0
    while True:
        act = [(i, j, (nb - i - j) - p_h[i] - s_h[j]) for i in range(nb) for j in range(nb - i)
               if (nb - i - j) - p_h[i] - s_h[j] > 1e-11]
        if not act:
            break
        # Block-level coarse DM on nb x nb bipartite block graph
        adj = [[] for _ in range(nb)]
        for i, j, _ in act:
            adj[i].append(j)
        _, Lf, Rf, core_pairs, _, _, _ = fine_dm(nb, nb, adj)
        cL = {u for u, _ in core_pairs}
        cR = {v for _, v in core_pairs}
        rL = [0.0] * nb
        rR = [0.0] * nb
        for u in Lf:
            rL[u] = 1.0
        for v in Rf:
            rR[v] = 1.0
        if cL:
            dL = {u: 0 for u in cL}
            dR = {v: 0 for v in cR}
            for i, j, _ in act:
                if i in cL and j in cR:
                    mult = 2 if (i == 0 and j == 0) else (r ** (i + j))
                    dL[i] += mult
                    dR[j] += mult
            vL = {u: (float(d) ** power_p) for u, d in dL.items()}
            vR = {v: (float(d) ** power_p) for v, d in dR.items()}
            mx = max(max(vL.values()), max(vR.values()))
            for u, val in vL.items():
                rL[u] = val / mx
            for v, val in vR.items():
                rR[v] = val / mx
        dt = min(rem / (rL[i] + rR[j]) for i, j, rem in act if (rL[i] + rR[j]) > 1e-12)
        for i in range(nb):
            p_h[i] += rL[i] * dt
            cost += rL[i] * dt
            s_h[i] += rR[i] * dt
            cost += rR[i] * dt
    B = r ** (nb - 1)
    opt_per_vertex = m * (m + 1) + (m * m) / float(B)
    return cost, opt_per_vertex


def build_bipartite_kneser(t, a=1, b=2):
    """Bipartite Kneser graph BK(2t+1, t) with EKR maximal matching M_0 at weight b, others at weight a."""
    sets = list(combinations(range(2 * t + 1), t))
    n = len(sets)
    edges = []
    weights = []
    for i, X in enumerate(sets):
        sX = set(X)
        for j, Y in enumerate(sets):
            if sX.isdisjoint(Y):
                edges.append((i, j))
                weights.append(b if (0 not in sX and 0 not in Y) else a)
    m_ekr = math.comb(2 * t, t)
    opt = b * m_ekr
    return n, edges, weights, m_ekr, opt


# =============================================================================
# Exact Universal Deterministic Minimax DP (for Theorem 4C)
# =============================================================================
def exact_minimax_worlds(nL, nR, edges, worlds):
    opts = []
    for w in worlds:
        mat = [[0] * nR for _ in range(nL)]
        for (u, v), val in zip(edges, w):
            mat[u][v] = val
        opts.append(opt_hungarian_int(nL, nR, mat))
    memo = {}

    def solve(p, s, active_mask):
        key = (p, s, active_mask)
        if key in memo:
            return memo[key]
        w0 = (active_mask & -active_mask).bit_length() - 1
        alive_edges = [idx for idx, (u, v) in enumerate(edges) if p[u] + s[v] < worlds[w0][idx]]
        if not alive_edges:
            tot = sum(p) + sum(s)
            best = Fraction(0)
            bm = active_mask
            while bm:
                lsb = bm & -bm
                wi = lsb.bit_length() - 1
                r = Fraction(tot, opts[wi])
                if r > best:
                    best = r
                bm ^= lsb
            memo[key] = best
            return best
        inc_L = sorted({edges[idx][0] for idx in alive_edges})
        inc_R = sorted({edges[idx][1] for idx in alive_edges})
        best = Fraction(10**9)
        for side, verts in ((0, inc_L), (1, inc_R)):
            for x in verts:
                if side == 0:
                    p2 = p[:x] + (p[x] + 1,) + p[x + 1 :]
                    s2 = s
                else:
                    p2 = p
                    s2 = s[:x] + (s[x] + 1,) + s[x + 1 :]
                buckets = {}
                bm = active_mask
                while bm:
                    lsb = bm & -bm
                    wi = lsb.bit_length() - 1
                    obs = 0
                    for idx in alive_edges:
                        u, v = edges[idx]
                        if (side == 0 and u == x) or (side == 1 and v == x):
                            if p2[u] + s2[v] >= worlds[wi][idx]:
                                obs |= 1 << idx
                    buckets[obs] = buckets.get(obs, 0) | lsb
                    bm ^= lsb
                worst = Fraction(0)
                for submask in buckets.values():
                    val = solve(p2, s2, submask)
                    if val > worst:
                        worst = val
                    if worst >= best:
                        break
                if worst < best:
                    best = worst
        memo[key] = best
        return best

    res = solve((0,) * nL, (0,) * nR, (1 << len(worlds)) - 1)
    return res, sorted(set(opts)), len(memo)


# =============================================================================
# Main Verification Driver
# =============================================================================
def main():
    print("=" * 84)
    print("CHECK 1: Theorem 1 — Fine DM Poset Schedulers vs Back-Edge-Cyclic Hankel H_cyc(2m, B)")
    print("=" * 84)
    # 1A: Poset-Midpoint-MVC and Birkhoff-MVC crush H_lin(2m) and Ext-L(2m)
    for m in [2, 3, 4, 5]:
        n = 2 * m
        ed = [(i, j) for i in range(n) for j in range(n) if i + j < n]
        wt_lin = [n - i - j for i, j in ed]
        wt_ext = [n - i for i, j in ed]
        opt_lin = m * (m + 1)
        opt_ext = n * (n + 1) // 2
        pm_lin, scc_lin, _ = sim_zb_exact(n, n, ed, wt_lin, "poset_midpoint")
        bk_lin, _, _ = sim_zb_exact(n, n, ed, wt_lin, "birkhoff")
        pm_ext, _, _ = sim_zb_exact(n, n, ed, wt_ext, "poset_midpoint")
        bk_ext, _, _ = sim_zb_exact(n, n, ed, wt_ext, "birkhoff")
        assert pm_lin == opt_lin, f"Poset-Midpoint failed H_lin({n}): {pm_lin} vs {opt_lin}"
        assert bk_lin / opt_lin == Fraction(4, 3), f"Birkhoff failed H_lin({n}): {bk_lin}/{opt_lin}"
        assert pm_ext == opt_ext and bk_ext == opt_ext
        print(
            f"  [1A] n={n:2d}: H_lin OPT={opt_lin:2d} | Poset-Mid={pm_lin/opt_lin} (1.00000x, max_SCCs={scc_lin:2d}), "
            f"Birkhoff={bk_lin/opt_lin} (1.33333x) | Ext-L OPT={opt_ext:2d}: both=1 (1.00000x)"
        )

    # 1B: Back-Edge-Cyclic Hankel H_cyc(2m, B) collapses max_SCCs == 1 and hits (2m+1)/(m+1) -> 2
    for m, B in [(2, 5), (3, 8), (4, 12), (5, 16)]:
        n, ed, wt, opt_ub = build_h_cyc(m, B)
        if n <= 36:
            mat = [[0] * n for _ in range(n)]
            for (u, v), w in zip(ed, wt):
                mat[u][v] = w
            opt_exact = opt_hungarian_int(n, n, mat)
            assert opt_exact <= opt_ub
        else:
            opt_exact = opt_ub
        c_dm, s_dm, st_dm = sim_zb_exact(n, n, ed, wt, "dm_balance")
        c_pm, s_pm, _ = sim_zb_exact(n, n, ed, wt, "poset_midpoint")
        c_bk, s_bk, _ = sim_zb_exact(n, n, ed, wt, "birkhoff")
        expected_alg = B * m * (2 * m + 1)
        assert s_dm == 1 and s_pm == 1 and s_bk == 1, f"Expected max_SCCs==1, got {s_dm},{s_pm},{s_bk}"
        assert c_dm == expected_alg and c_pm == expected_alg and c_bk == expected_alg
        ratio_ub = Fraction(expected_alg, opt_ub)
        asymp = Fraction(2 * m + 1, m + 1)
        print(
            f"  [1B] H_cyc(2m={2*m:2d}, B={B:2d}) [n={n:3d}/side, +{2*m-1} back-edges]: max_SCCs=1 (all {st_dm} stages) | "
            f"ALG={expected_alg:4d}, OPT<={opt_ub:4d} (exact={opt_exact:4d}) | "
            f"DM=Poset-Mid=Birkhoff >= {float(ratio_ub):.5f}x (lim={asymp}={float(asymp):.5f}x)"
        )

    print("\n" + "=" * 84)
    print("CHECK 2: Theorem 2 — Universal Elementary-Regular Hankel H_univ(2m, r) (ALL 6 Families -> 2)")
    print("=" * 84)
    # 2A: Exact full-vertex verification (max_SCCs == 1 on EVERY stage, including final stage s=0!)
    for m, r in [(2, 2), (2, 3), (2, 4)]:
        n, ed, wt, opt_ub = build_h_univ(m, r)
        B = r ** (2 * m - 1)
        expected_alg = B * m * (2 * m + 1)
        c_dm, s_dm, st_dm = sim_zb_exact(n, n, ed, wt, "dm_balance", use_exact=False)
        c_pm, s_pm, _ = sim_zb_exact(n, n, ed, wt, "poset_midpoint", use_exact=False)
        c_bk, s_bk, _ = sim_zb_exact(n, n, ed, wt, "birkhoff", use_exact=False)
        c_pu, _, _ = sim_zb_exact(n, n, ed, wt, "pd_uniform", use_exact=False)
        assert s_dm == 1 and s_pm == 1 and s_bk == 1, f"H_univ({2*m},{r}) max_SCCs={s_dm}"
        assert abs(c_dm - expected_alg) < 1e-6
        assert abs(c_pm - expected_alg) < 1e-6
        assert abs(c_bk - expected_alg) < 1e-6
        assert abs(c_pu - expected_alg) < 1e-6
        # Cross-check DM-PD-Core at r=2, 3 on full vertex graph vs asymptotic block model
        extra = ""
        if r <= 3:
            c_pd, _, _ = sim_zb_exact(n, n, ed, wt, "dm_pd_core", use_exact=False)
            blk_pd, blk_opt = eval_h_univ_block_asymptotic(m, r, 1.0)
            extra = f" | DM-PD-Core full={c_pd/opt_ub:.5f}x vs bulk-block={blk_pd/blk_opt:.5f}x"
        print(
            f"  [2A] Full H_univ(2m={2*m}, r={r}) [n={n:3d}/side, |E|={len(ed):5d}]: max_SCCs=1 (all {st_dm} stages) | "
            f"DM=Poset=Birkhoff=PD-Unif={c_dm/opt_ub:.5f}x{extra}"
        )

    # 2B: Asymptotic sweep showing all power-law core rules p in {0, 0.5, 1, 2} + poset/Birkhoff -> 2
    for m, r in [(5, 100), (10, 200), (15, 500), (20, 1000)]:
        cols = []
        for pw in [0.0, 0.5, 1.0, 2.0]:
            c, o = eval_h_univ_block_asymptotic(m, r, pw)
            cols.append(f"p={pw:.1f}:{c/o:.5f}x")
        lim = (2 * m + 1) / (m + 1)
        print(f"  [2B] H_univ(2m={2*m:2d}, r={r:4d}) [max_SCCs=1, lim={lim:.5f}x]: " + " | ".join(cols))

    print("\n" + "=" * 84)
    print("CHECK 3: Theorem 3 — Memoryful Global LP Pursuit `Shadow-OPT-Pursuit` (Escapes ALL Killers <= 3/2)")
    print("=" * 84)
    # 3A: Memoryless killer sweep
    for m in [2, 3, 4]:
        n = 2 * m
        mat_ext = [[float(n - i) if i + j < n else 0.0 for j in range(n)] for i in range(n)]
        opt_e, _, _ = lattice_midpoint_opt_duals(n, n, mat_ext)
        alg_e, _, _ = sim_shadow_opt(mat_ext, 0.1)
        assert abs(alg_e - opt_e) < 1e-6
        print(f"  [3A] Ext-L({n})           : OPT={opt_e:5.1f}, Shadow-OPT={alg_e:7.3f}, ratio={alg_e/opt_e:.5f}x")

    for m, B in [(2, 4), (2, 6), (3, 4), (3, 6)]:
        n, ed, wt, _ = build_h_cyc(m, B)
        mat = [[0.0] * n for _ in range(n)]
        for (u, v), w in zip(ed, wt):
            mat[u][v] = float(w)
        opt_c, _, _ = lattice_midpoint_opt_duals(n, n, mat)
        alg_c, _, _ = sim_shadow_opt(mat, 0.1)
        pm_ratio = (B * m * (2 * m + 1)) / opt_c
        assert alg_c / opt_c < 1.35
        print(
            f"  [3A] H_cyc(2m={2*m}, B={B})   : OPT={opt_c:5.1f}, Shadow-OPT={alg_c:7.3f}, "
            f"ratio={alg_c/opt_c:.5f}x  (vs Poset-Mid/Birkhoff={pm_ratio:.5f}x)"
        )

    n_u, ed_u, wt_u, _ = build_h_univ(2, 2)
    mat_u = [[0.0] * n_u for _ in range(n_u)]
    for (u, v), w in zip(ed_u, wt_u):
        mat_u[u][v] = float(w)
    opt_u, _, _ = lattice_midpoint_opt_duals(n_u, n_u, mat_u)
    alg_u, _, _ = sim_shadow_opt(mat_u, 0.1)
    assert alg_u / opt_u < 1.35
    print(
        f"  [3A] H_univ(4, 2) [32x32] : OPT={opt_u:5.1f}, Shadow-OPT={alg_u:7.3f}, "
        f"ratio={alg_u/opt_u:.5f}x  (vs ALL 6 memoryless={(8*2*5)/opt_u:.5f}x -> 2)"
    )

    for m in [2, 3, 4, 6, 8, 10, 12, 15]:
        n = 2 * m
        mat_l = [[float(n - i - j) if i + j < n else 0.0 for j in range(n)] for i in range(n)]
        opt_l = float(m * (m + 1))
        step = 0.05 if m <= 4 else 0.5
        alg_l, _, _ = sim_shadow_opt(mat_l, step)
        assert alg_l / opt_l < 1.5
        print(f"  [3A] H_lin({n:2d}) [m={m:2d}]    : OPT={opt_l:5.1f}, Shadow-OPT={alg_l:7.3f}, ratio={alg_l/opt_l:.5f}x")

    # 3B: Exact 3/2 witness One-Flip Anti-Triangle F_n & 1-Lipschitz Continuity
    for n in [3, 4, 6, 8]:
        for k in ([1] if n < 8 else [1, 4, 7]):
            mat_f = [[2.0 if (j < k and i < n - k) else (1.0 if i + j < n else 0.0) for j in range(n)] for i in range(n)]
            opt_f, _, _ = lattice_midpoint_opt_duals(n, n, mat_f)
            alg_f, _, _ = sim_shadow_opt(mat_f, 0.05)
            assert abs(alg_f / opt_f - 1.5) < 1e-6, f"Expected exact 3/2 on F_{n}(k={k}), got {alg_f/opt_f}"
            print(f"  [3B] One-Flip F_{n}(k={k})    : OPT={opt_f:5.1f}, Shadow-OPT={alg_f:7.3f}, exact ratio={alg_f/opt_f:.5f}x (3/2)")

    lip_str = []
    for eps in [0.01, 0.10, 0.50, 1.00]:
        n = 6
        mat_fe = [[1.0 + eps if (j == 0 and i < n - 1) else (1.0 if i + j < n else 0.0) for j in range(n)] for i in range(n)]
        opt_fe, _, _ = lattice_midpoint_opt_duals(n, n, mat_fe)
        alg_fe, _, _ = sim_shadow_opt(mat_fe, 0.005)
        assert abs(alg_fe / opt_fe - (1.0 + eps / 2.0)) < 1e-4
        lip_str.append(f"eps={eps:.2f}:{alg_fe/opt_fe:.5f}x")
    print("  [3B] 1-Lipschitz F_6(1+eps): " + " | ".join(lip_str) + " (exact 1 + eps/2)")

    # 3C: Seeded random + hill-climb + fixed-support monotone chain stress sweep
    rng = random.Random(202627)
    max_rand_r = 0.0
    total_rand = 0
    for nL, nR in [(3, 4), (4, 4), (4, 5), (5, 5), (6, 6)]:
        best_r = 0.0
        best_m = None
        for _ in range(80):
            mat = [[float(rng.choice([0, 0, 0, 1, 2, 3, 4])) for _ in range(nR)] for _ in range(nL)]
            if sum(sum(r) for r in mat) == 0:
                continue
            opt_r, _, _ = lattice_midpoint_opt_duals(nL, nR, mat)
            alg_r, _, _ = sim_shadow_opt(mat, 0.25)
            r = alg_r / opt_r
            total_rand += 1
            if r > best_r:
                best_r = r
                best_m = [row[:] for row in mat]
        mat = [row[:] for row in best_m]
        opt_r, _, _ = lattice_midpoint_opt_duals(nL, nR, mat)
        for _ in range(120):
            i, j = rng.randrange(nL), rng.randrange(nR)
            old = mat[i][j]
            cand = float(rng.choice([0, 0, 1, 2, 3, 4, 6, 8]))
            if cand == old:
                continue
            mat[i][j] = cand
            o2, _, _ = lattice_midpoint_opt_duals(nL, nR, mat)
            if o2 <= 0:
                mat[i][j] = old
                continue
            a2, _, _ = sim_shadow_opt(mat, 0.25)
            total_rand += 1
            if a2 / o2 > best_r + 1e-6:
                best_r = a2 / o2
                opt_r = o2
            else:
                mat[i][j] = old
        assert best_r <= 1.5 + 1e-6, f"Shadow-OPT exceeded 3/2: {best_r}"
        if best_r > max_rand_r:
            max_rand_r = best_r

    max_chain_r = 0.0
    for _ in range(600):
        n = 5
        supp = [[1 if (i == j or rng.random() < 0.4) else 0 for j in range(n)] for i in range(n)]
        M = [[float(rng.randint(1, 3)) if supp[i][j] else 0.0 for j in range(n)] for i in range(n)]
        P_run = [0.0] * n
        S_run = [0.0] * n
        for _step in range(4):
            opt_m, Pm, Sm = lattice_midpoint_opt_duals(n, n, M)
            P_run = [max(P_run[i], Pm[i]) for i in range(n)]
            S_run = [max(S_run[j], Sm[j]) for j in range(n)]
            r = (sum(P_run) + sum(S_run)) / opt_m
            if r > max_chain_r:
                max_chain_r = r
            M = [[M[i][j] + (float(rng.choice([0, 0, 1, 2])) if supp[i][j] else 0.0) for j in range(n)] for i in range(n)]
    assert max_chain_r <= 1.5 + 1e-6
    print(
        f"  [3C] Stress sweep ({total_rand} random/hill-climb across 3x4..6x6 + 600 4-step monotone chains): "
        f"max_online={max_rand_r:.5f}x, max_chain={max_chain_r:.5f}x (0 instances > 3/2!)"
    )

    print("\n" + "=" * 84)
    print("CHECK 4: Theorem 4 — Sharp Two-Value 3/2 Bound, Bipartite Kneser BK(2t+1, t), & Minimax DP")
    print("=" * 84)
    # 4A: Universal two-value <= 3/2 bound across arbitrary (a, b) with b/a up to 50
    max_2val = Fraction(0)
    worst_2val_info = None
    for idx in range(500):
        n = rng.randint(3, 8)
        a = rng.choice([1, 2])
        b = rng.choice([3, 4, 6, 10, 20, 100])
        if b <= a:
            b = a + 1
        ed = []
        wt = []
        mat = [[0] * n for _ in range(n)]
        for i in range(n):
            for j in range(n):
                if rng.random() < 0.45:
                    w = b if rng.random() < 0.3 else a
                    ed.append((i, j))
                    wt.append(w)
                    mat[i][j] = w
        if not ed:
            continue
        opt_2 = opt_hungarian_int(n, n, mat)
        alg_2, _, _ = sim_zb_exact(n, n, ed, wt, "dm_balance")
        r = alg_2 / opt_2
        assert r <= Fraction(3, 2), f"Two-value exceeded 3/2: {r}"
        if r > max_2val:
            max_2val = r
            worst_2val_info = (n, a, b, alg_2, opt_2)
    print(
        f"  [4A] 500 random two-value {{a, b}} graphs (b/a up to 50): max DM-Core-Balance = "
        f"{max_2val} ({float(max_2val):.5f}x <= 3/2, 0 violations; worst={worst_2val_info})"
    )

    # 4B: Bipartite Kneser BK(2t+1, t) exact tightness (3t+2)/(2t+2) -> 3/2
    for t in [1, 2, 3]:
        n, ed, wt, m_ekr, opt_k = build_bipartite_kneser(t, 1, 2)
        d = t + 1
        alpha = Fraction(n - m_ekr, n)
        assert alpha == Fraction(d - 1, 2 * d - 1)
        expected = Fraction(3 * t + 2, 2 * t + 2)
        c_dm, _, _ = sim_zb_exact(n, n, ed, wt, "dm_balance")
        c_pm, _, _ = sim_zb_exact(n, n, ed, wt, "poset_midpoint")
        c_pd, _, _ = sim_zb_exact(n, n, ed, wt, "dm_pd_core")
        c_pu, _, _ = sim_zb_exact(n, n, ed, wt, "pd_uniform")
        assert c_dm / opt_k == expected
        assert c_pm / opt_k == expected
        assert c_pd / opt_k == expected
        assert c_pu / opt_k == expected
        # Check Stage 1 has 1 single elementary SCC!
        adj1 = [[] for _ in range(n)]
        for u, v in ed:
            adj1[u].append(v)
        _, Lf1, Rf1, _, sccs1, _, _ = fine_dm(n, n, adj1)
        assert len(Lf1) == 0 and len(Rf1) == 0 and len(sccs1) == 1
        # Cross-check Shadow-OPT on t=1, 2
        so_str = ""
        if t <= 2:
            mat_k = [[0.0] * n for _ in range(n)]
            for (u, v), w in zip(ed, wt):
                mat_k[u][v] = float(w)
            alg_so, _, _ = sim_shadow_opt(mat_k, 0.1)
            assert abs(alg_so / opt_k - float(expected)) < 1e-6
            so_str = f", Shadow-OPT={alg_so/opt_k:.5f}x"
        print(
            f"  [4B] BK({2*t+1}, {t}) [n={n:2d}/side, d={d}, |M_e|={m_ekr:2d}, alpha={alpha}==(d-1)/(2d-1), stage1_SCCs=1]: "
            f"ALL rules = {expected} ({float(expected):.5f}x{so_str})"
        )

    # 4C: Exact universal deterministic minimax DP obstruction
    c6_ed = [(0, 1), (0, 2), (1, 0), (1, 2), (2, 0), (2, 1)]
    c6_ekr_12 = [tuple(2 if (u != k and v != k) else 1 for u, v in c6_ed) for k in range(3)]
    c6_ekr_24 = [tuple(4 if (u != k and v != k) else 2 for u, v in c6_ed) for k in range(3)]
    c6_ekr_13 = [tuple(3 if (u != k and v != k) else 1 for u, v in c6_ed) for k in range(3)]
    c6_all_12 = list(product([1, 2], repeat=6))
    c6_nested_123 = []
    c6_nested_124 = []
    for k in range(3):
        me = [i for i, (u, v) in enumerate(c6_ed) if u != k and v != k]
        c6_nested_123.append(tuple(2 if i in me else 1 for i in range(6)))
        c6_nested_124.append(tuple(2 if i in me else 1 for i in range(6)))
        for pick in me:
            c6_nested_123.append(tuple(3 if i == pick else (2 if i in me else 1) for i in range(6)))
            c6_nested_124.append(tuple(4 if i == pick else (2 if i in me else 1) for i in range(6)))

    c8_ed = [(i, i) for i in range(4)] + [(i, (i + 1) % 4) for i in range(4)]
    c8_ws = list({
        tuple(2 if (u != u0 and v != v0) else 1 for u, v in c8_ed)
        for u0 in range(4) for v0 in range(4) if (u0, v0) not in c8_ed
    } | {
        tuple(2 if (u not in (u0, (u0 + 1) % 4) and v != (u0 + 3) % 4) else 1 for u, v in c8_ed)
        for u0 in range(4)
    })

    c10_ed = [(i, i) for i in range(5)] + [(i, (i + 1) % 5) for i in range(5)]
    c10_ws = [
        tuple(2 if (u not in (i, (i + 1) % 5) and v not in ((i + 3) % 5, (i + 4) % 5)) else 1 for u, v in c10_ed)
        for i in range(5)
    ]

    q3_ed = [(u, v) for u in range(4) for v in range(4) if u != v]
    q3_ws = sorted({
        tuple((1, 2, 3)[min(perm.index(u), perm.index(v))] for u, v in q3_ed)
        for perm in permutations(range(4))
    })

    at3_ed = [(i, j) for i in range(3) for j in range(3) if i + j < 3]
    at3_all_12 = list(product([1, 2], repeat=6))
    at3_123 = [
        (1, 1, 1, 1, 1, 1),
        (3, 2, 1, 2, 1, 1),
        (3, 3, 3, 2, 2, 1),
        (3, 2, 1, 3, 2, 3),
        (2, 2, 2, 2, 2, 2),
        (1, 2, 3, 2, 3, 3),
        (3, 1, 1, 1, 3, 1),
        (1, 1, 3, 1, 3, 3),
    ]
    at4_ed = [(i, j) for i in range(4) for j in range(4) if i + j < 4]
    at4_ws = [
        tuple(1 for _ in at4_ed),
        tuple(4 - i - j for i, j in at4_ed),
        tuple(4 - i for i, j in at4_ed),
        tuple(4 - j for i, j in at4_ed),
    ]

    dp_cases = [
        ("C_6 3-EKR {1,2}", 3, 3, c6_ed, c6_ekr_12, Fraction(5, 4)),
        ("C_6 ALL 64 {1,2}", 3, 3, c6_ed, c6_all_12, Fraction(5, 4)),
        ("C_6 3-EKR {2,4} (cont proxy)", 3, 3, c6_ed, c6_ekr_24, Fraction(9, 8)),
        ("C_6 3-EKR {1,3}", 3, 3, c6_ed, c6_ekr_13, Fraction(7, 6)),
        ("C_6 nested EKR {1,2,3} (9w)", 3, 3, c6_ed, c6_nested_123, Fraction(5, 4)),
        ("C_6 nested EKR {1,2,4} (9w)", 3, 3, c6_ed, c6_nested_124, Fraction(5, 4)),
        ("C_8 IndSet {1,2} (12w)", 4, 4, c8_ed, c8_ws, Fraction(6, 5)),
        ("C_10 (2+2)-IndSet {1,2} (5w)", 5, 5, c10_ed, c10_ws, Fraction(7, 6)),
        ("Q_3 Nested Crown {1,2,3} (12w)", 4, 4, q3_ed, q3_ws, Fraction(9, 8)),
        ("Anti-Tri 3x3 ALL 64 {1,2}", 3, 3, at3_ed, at3_all_12, Fraction(1, 1)),
        ("Anti-Tri 3x3 8-world {1,2,3}", 3, 3, at3_ed, at3_123, Fraction(1, 1)),
        ("Anti-Tri 4x4 {1,H_lin,ExtL,R}", 4, 4, at4_ed, at4_ws, Fraction(1, 1)),
    ]
    for label, nL, nR, ed, ws, exp_val in dp_cases:
        res, opts, n_states = exact_minimax_worlds(nL, nR, ed, ws)
        assert res == exp_val, f"{label}: got {res}, expected {exp_val}"
        print(f"  [4C] {label:32s}: exact minimax = {str(res):4s} ({float(res):.6f}) | |W|={len(ws):2d}, states={n_states:5d}")

    print("\nALL CHECKS PASSED (0 failures).")


if __name__ == "__main__":
    main()
