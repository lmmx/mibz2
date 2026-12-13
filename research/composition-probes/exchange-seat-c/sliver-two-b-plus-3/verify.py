"""Constructive verifier for Round 8 Sliver 2 B + 3 ceiling theorems
(answering 2026-12-11-1640-seat-c-sliver-two-refutation#1):

  - Theorem 1 (Unconditional end_L(b_t) >= S_r closure at <= B + 2 & strict Subcase 2B):
      Extends Round 7 Theorem 2a (>) to end_L(b_t) = S_r, closing every end_L(b_t) >= S_r
      column at dist(b_q -> D_a) <= B + 2 unconditionally, and sharpening Subcase 2B
      (end_L(b_t) < S_r) to the strict inequality c_{< j} <= delta < A_{>= G_r} = |U_r|.
  - Theorem 2 (Unified a_{k_a}-Wrap & c_{p_c}-Sandwich Closure at <= B + 3):
      Closes the entire W_last core of strict Subcase 2B (including the B + 3 sharpness
      locus) at min(dist(b_q -> D_a), dist(b_q -> D_c)) <= B + 3 in the single-(a*, c*)
      relaxation:
        * Lemma 2.1 (G_r-Direct-Access, unified P = 0 and P > 0)
        * Lemma 2.2 (U_r-c_x Closure: any c_x, j <= x <= p_c overlapping U_r)
        * Theorem 2a (W_last = c_x, j <= x <= p_c)
        * Theorem 2b (W_last = a_x, P = 0 or h <= x <= p_a)
        * Theorem 2c (W_last = b_1, m >= 2)
        * Theorem 2d (W_last = b_m, R_m = c_x with x >= j: D_a <= B + 3 except at
          m_b = 1, sigma' = 1 where D_c <= B + 3 for every c-run D_c)
        * Theorem 2e (W_last = b_m, R_m = a_x with P = 0 and G_m = {a_{p_a}}, via
          the 4-line c_{p_c}-Sandwich Impossibility Lemma)
  - Theorem 3 (Primitive n = 113 separation witness: dist(b_q -> D_a) = B + 4 at m_b = 1):
      Verifies a compact primitive single-cycle Sliver 2 column at n = 113, B = 12,
      K = (6, 12, 6), m = 2, m_b = 1, P = 0, s = 1, d_tail = 1 whose exact distance
      from b_3 to a_5 is 16 = B + 4 (verified directly on the published journal oracles),
      while max dist(b_3 -> D_c) = 15 = B + 3 at c_1 (and <= 14 = B + 2 for post-E c_v),
      proving that switching to D_c at m_b = 1, sigma' = 1 is strictly necessary.
  - Theorem 4 (Half-Length c-Trace Lemma, b_t-Barrier & W_last = b_ell Closure):
      Constructively verifies the 2-rule Half-Length c-Trace invariants (c_{w_1} strictly
      after b_t, 2d <= u_c for all d >= 1, and 2d + 1 <= u_c when sigma' = 1 and Z_d = a_z)
      and the resulting <= B + 3 closure for W_last = b_ell (1 <= ell < m) when c_j offers
      some b_{ell'} with ell' <= ell.
  - Exhaustive (n = 6..12) + Large-Scale Constructive & Residual-Regime Adversarial Audit:
      Verifies 0 constructive failures across all exhaustive primitive n = 6..12 Sliver 2
      columns and thousands of randomized/mutated Sliver 2 columns, and runs dedicated
      adversarial hill-climbing inside the three formally unclosed residual regimes.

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


def analyze_sliver2_meta(runs, by_ch, succ, tgt_adj, meta, k):
    A, B_cnt, C, C0, n = meta
    ka, kb, kc = k["a"], k["b"], k["c"]
    b_idxs, c_idxs, a_idxs = by_ch["b"], by_ch["c"], by_ch["a"]
    P = runs[b_idxs[0]][3]
    Q = runs[b_idxs[-1]][3] + (runs[b_idxs[-1]][2] - runs[b_idxs[-1]][1])
    if not (P < A and Q > C0):
        return None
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
    end_br = runs[b_idxs[r - 1]][3] + (runs[b_idxs[r - 1]][2] - runs[b_idxs[r - 1]][1])
    t_idx = None
    for idx in range(r, kb):
        _, lo, hi, _ = runs[b_idxs[idx]]
        if lo < end_br <= hi:
            t_idx = idx
            break
    assert t_idx is not None
    c_before_gr = sum(hi - lo for ch, lo, hi, pos in runs if ch == "c" and pos < end_br)
    S_r = C0 + c_before_gr
    end_bt = runs[b_idxs[t_idx]][3] + (runs[b_idxs[t_idx]][2] - runs[b_idxs[t_idx]][1])
    a_ge_gr = sum(hi - lo for ch, lo, hi, pos in runs if ch == "a" and pos >= end_br)
    c_eff = sum(hi - lo for ch, lo, hi, pos in runs if ch == "c" and pos < Pm1)
    s_runs = [i for i, (_, _, _, pos) in enumerate(runs) if pos >= Q]
    s = len(s_runs)
    s_a = sum(1 for i in s_runs if runs[i][0] == "a")
    s_c = sum(1 for i in s_runs if runs[i][0] == "c")
    d_tail = 0 if c_idxs[-1] in tgt_adj[b_idxs[-1]] else 1
    p_prime = ka_eff + kc_eff
    sigma_prime = (ka + kc) - p_prime - (kb - m - 1)
    return {
        "A": A, "C0": C0, "n": n, "P": P, "Q": Q,
        "ka": ka, "kb": kb, "kc": kc, "B": ka + kc,
        "m": m, "r": r, "mb": kb - r, "kb_p": kb - m,
        "Pm1": Pm1, "ka_eff": ka_eff, "kc_eff": kc_eff,
        "p_prime": p_prime, "sigma_prime": sigma_prime,
        "t_idx": t_idx, "S_r": S_r, "end_bt": end_bt, "end_br": end_br,
        "a_ge_gr": a_ge_gr, "c_eff": c_eff, "s": s, "s_a": s_a, "s_c": s_c,
        "d_tail": d_tail,
    }


def cover_run(runs, pos_target):
    for i, (_, lo, hi, pos) in enumerate(runs):
        if pos <= pos_target < pos + (hi - lo):
            return i
    raise AssertionError(f"Position {pos_target} not covered")


def half_length_c_trace(runs, by_ch, succ, tgt_adj, info, cy):
    """Lemma 4.1: 2-rule Half-Length c-Trace from Y = c_y in G_r.
    Asserts all theoretical invariants:
      - start_L(c_{w_k}) < lo_F(c_{w_k}) and end_L(c_{w_k}) < hi_F(c_{w_k})
      - c_{w_1} lies strictly after b_t (b_t-Barrier)
      - 2d <= u_c for all d >= 1
      - 2d + 1 <= u_c when sigma' == 1 and Z_d is an a-run
    """
    c = by_ch["c"]
    chain = [cy]
    cur = cy
    k = 0
    while True:
        _, lo_cur, hi_cur, pos_cur = runs[cur]
        end_cur = pos_cur + (hi_cur - lo_cur)
        assert pos_cur < lo_cur and end_cur < hi_cur
        if k >= 1 and end_cur >= lo_cur:
            nxt = cur + 1
            assert runs[nxt][3] == end_cur and runs[nxt][0] in ("a", "b")
            assert cur in tgt_adj[nxt]
            zd = nxt
            break
        cov = cover_run(runs, hi_cur - 1)
        assert cur in tgt_adj[cov]
        if runs[cov][0] in ("a", "b"):
            zd = cov
            break
        assert c.index(cov) > c.index(cur)
        if k >= 1:
            assert c.index(cur) >= c.index(chain[-2]) + 2
        chain.append(cov)
        cur = cov
        k += 1

    d = len(chain) - 1
    u_c = sum(1 for ci in c if runs[ci][3] >= info["end_br"])
    if d >= 1:
        assert runs[chain[1]][3] >= info["end_bt"], "b_t-Barrier violated!"
        assert 2 * d <= u_c, f"Half-length bound 2d <= u_c failed: d={d}, u_c={u_c}"
        if info["sigma_prime"] == 1 and runs[zd][0] == "a":
            assert 2 * d + 1 <= u_c, f"Tight sigma'=1 bound 2d+1 <= u_c failed: d={d}, u_c={u_c}"
    return zd, chain


def classify_wlast(runs, by_ch, tgt_adj, info):
    b, c, a = by_ch["b"], by_ch["c"], by_ch["a"]
    br1 = b[info["r"]]
    c_j = min((u for u in tgt_adj[br1] if runs[u][0] == "c"), key=lambda u: c.index(u))
    j0 = c.index(c_j)
    a_off_b1 = [u for u in tgt_adj[b[0]] if runs[u][0] == "a"]
    h0 = a.index(min(a_off_b1, key=lambda u: a.index(u))) if a_off_b1 else 0
    wlast = cover_run(runs, info["A"] - 1)
    wch = runs[wlast][0]
    if wch == "c":
        return ("Thm2a_c>=j" if c.index(wlast) >= j0 else "Res3_c<j"), wlast, j0, h0
    if wch == "a":
        if info["P"] == 0 or a.index(wlast) >= h0:
            return "Thm2b_a>=h", wlast, j0, h0
        return "Res4_a<h", wlast, j0, h0
    ell = b.index(wlast) + 1
    if ell == 1 and info["m"] >= 2:
        return "Thm2c_b1", wlast, j0, h0
    if ell < info["m"]:
        # Check whether c_j offers some b_{ell'} with ell' <= ell
        if any(runs[v][0] == "b" and b.index(v) < ell for v in tgt_adj[c_j]):
            return "Thm4a_bell_cj_hit", wlast, j0, h0
        return "Res1_bell_cj_miss", wlast, j0, h0
    # ell == m
    hi_bm = runs[wlast][2]
    rm = cover_run(runs, hi_bm - 1)
    if runs[rm][0] == "c" and c.index(rm) >= j0:
        return "Thm2d_bm_Rm=c>=j", wlast, j0, h0
    bm_end = runs[wlast][3] + (runs[wlast][2] - runs[wlast][1])
    gm_runs = [i for i, r_ in enumerate(runs) if bm_end <= r_[3] < info["Pm1"]]
    if info["P"] == 0 and len(gm_runs) == 1 and runs[rm][0] == "a":
        return "Thm2e_bm_Gm={a}", wlast, j0, h0
    return "Res2_bm_multi", wlast, j0, h0


def prove_sliver2_b_plus_3(runs, by_ch, succ, tgt_adj, info, q0, da_idx, dc_idx=None):
    """Pure constructive prover (NO BFS fallback!) implementing Theorems 1, 2, 4."""
    b, c, a = by_ch["b"], by_ch["c"], by_ch["a"]
    B = info["B"]
    m, r, mb, P, Pm1, A = info["m"], info["r"], info["mb"], info["P"], info["Pm1"], info["A"]

    def ok_a(path, tag, cap=None):
        lim = (B + 3) if cap is None else cap
        if len(path) <= lim:
            verify_path(path, b[q0], succ, tgt_adj, {da_idx})
            return path, tag
        return None

    def ok_c(path, tag):
        if dc_idx is not None and len(path) <= B + 3:
            verify_path(path, b[q0], succ, tgt_adj, {dc_idx})
            return path, tag
        return None

    # === THEOREM 1: end_L(b_t) >= S_r closes at <= B + 2 unconditionally ===
    if info["end_bt"] >= info["S_r"]:
        t_idx = info["t_idx"]
        c_off = [u for u in tgt_adj[b[t_idx]] if runs[u][0] == "c"]
        c_mt = max(c_off, key=lambda u: c.index(u))
        a_off_b1 = [u for u in tgt_adj[b[0]] if runs[u][0] == "a"]
        h0 = a.index(min(a_off_b1, key=lambda u: a.index(u))) if a_off_b1 else 0
        r_star = cover_run(runs, runs[da_idx][1])
        ch_rs = runs[r_star][0]
        if ch_rs == "b":
            return ok_a(succ_walk(b[q0], b[-1], succ) + succ_walk(b[0], r_star, succ) + [da_idx], "Thm1_R*=b", B + 2)
        if ch_rs == "a" and (P == 0 or a.index(r_star) >= h0):
            start_a = a[0] if P == 0 else a[h0]
            return ok_a(succ_walk(b[q0], b[-1], succ) + [b[0]] + succ_walk(start_a, r_star, succ) + [da_idx], "Thm1_R*=a>=h", B + 2)
        if ch_rs == "c":
            c_target = r_star
            tail_from_ct = [c_target, da_idx]
        else:
            chain = [da_idx, r_star]
            cur = r_star
            while True:
                cov = cover_run(runs, runs[cur][1])
                chain.append(cov)
                if runs[cov][0] == "c":
                    c_target = cov
                    break
                cur = cov
            tail_from_ct = list(reversed(chain))
        if info["end_bt"] == info["S_r"]:
            br1 = b[r]
            c_j = min((u for u in tgt_adj[br1] if runs[u][0] == "c"), key=lambda u: c.index(u))
            if c.index(c_target) >= c.index(c_j):
                return ok_a(
                    succ_walk(b[q0], br1, succ) + succ_walk(c_j, c_target, succ) + tail_from_ct[1:],
                    "Thm1_eq_ct>=j", B + 2,
                )
        return ok_a(
            succ_walk(b[q0], b[r - 1], succ) + [b[t_idx]] + succ_walk(c_mt, c[-1], succ)
            + succ_walk(c[0], c_target, succ) + tail_from_ct[1:],
            "Thm1_end_bt>=Sr", B + 2,
        )

    # Strict Subcase 2B: end_L(b_t) < S_r => c_{< j} <= delta < A_{>= G_r} strictly
    br1 = b[r]
    c_j = min((u for u in tgt_adj[br1] if runs[u][0] == "c"), key=lambda u: c.index(u))
    j0 = c.index(c_j)
    delta = runs[br1][3] - info["C0"]
    c_lt_j = sum(runs[c[i]][2] - runs[c[i]][1] for i in range(j0))
    assert c_lt_j <= delta < info["a_ge_gr"] < info["c_eff"], "Strict Theorem 1 inequality failed!"

    a_off_b1 = [u for u in tgt_adj[b[0]] if runs[u][0] == "a"]
    h0 = a.index(min(a_off_b1, key=lambda u: a.index(u))) if a_off_b1 else 0

    # === LEMMA 2.1: G_r-Direct-Access (R* covering lo_F(da_idx)) ===
    r_star = cover_run(runs, runs[da_idx][1])
    ch_rs = runs[r_star][0]
    if ch_rs == "b":
        res = ok_a(succ_walk(b[q0], b[-1], succ) + succ_walk(b[0], r_star, succ) + [da_idx], "L2.1_R*=b", B + 1)
        if res: return res
    if ch_rs == "c" and c.index(r_star) >= j0:
        res = ok_a(succ_walk(b[q0], br1, succ) + succ_walk(c_j, r_star, succ) + [da_idx], "L2.1_R*=c>=j", B + 1)
        if res: return res
    if ch_rs == "a" and (P == 0 or a.index(r_star) >= h0):
        start_a = a[0] if P == 0 else a[h0]
        res = ok_a(succ_walk(b[q0], b[-1], succ) + [b[0]] + succ_walk(start_a, r_star, succ) + [da_idx], "L2.1_R*=a>=h", B + 1)
        if res: return res

    if ch_rs == "c":
        c_target = r_star
        tail_from_ct = [c_target, da_idx]
    else:
        chain = [da_idx, r_star]
        cur = r_star
        while True:
            cov = cover_run(runs, runs[cur][1])
            chain.append(cov)
            if runs[cov][0] == "c":
                c_target = cov
                break
            cur = cov
        tail_from_ct = list(reversed(chain))
        if c.index(c_target) >= j0:
            res = ok_a(succ_walk(b[q0], br1, succ) + succ_walk(c_j, c_target, succ) + tail_from_ct[1:], "L2.1_CaseB_s>=j", B + 1)
            if res: return res

    a_ka = a[-1]
    c_kc = c[-1]
    wrap_tail = [a_ka, c_kc] + succ_walk(c[0], c_target, succ) + tail_from_ct[1:]

    def reach_az(az, suffix_from_az, prefix_tag):
        z_idx = a.index(az)
        for allow_walk in (False, True):
            for u in range(len(runs)):
                if runs[u][3] >= Pm1:
                    break
                ch = runs[u][0]
                if ch == "c" and c.index(u) < j0:
                    continue
                if ch == "a" and P > 0 and a.index(u) < h0:
                    continue
                if not allow_walk:
                    if az not in tgt_adj[u]:
                        continue
                    a_walk = [az]
                else:
                    hits = [v for v in tgt_adj[u] if runs[v][0] == "a" and runs[v][3] >= info["end_br"] and a.index(v) <= z_idx]
                    if not hits:
                        continue
                    az0 = max(hits, key=lambda v: a.index(v))
                    a_walk = succ_walk(az0, az, succ)
                tail = a_walk + suffix_from_az[1:]
                if ch == "c":
                    res = ok_a(succ_walk(b[q0], br1, succ) + succ_walk(c_j, u, succ) + tail, f"{prefix_tag}_W=c{'_w' if allow_walk else ''}")
                    if res: return res
                elif ch == "a":
                    start_a = a[0] if P == 0 else a[h0]
                    res = ok_a(succ_walk(b[q0], b[-1], succ) + [b[0]] + succ_walk(start_a, u, succ) + tail, f"{prefix_tag}_W=a{'_w' if allow_walk else ''}")
                    if res: return res
                elif ch == "b":
                    res = ok_a(succ_walk(b[q0], b[-1], succ) + succ_walk(b[0], u, succ) + tail, f"{prefix_tag}_W=b{'_w' if allow_walk else ''}")
                    if res: return res
                    u_bidx = b.index(u)
                    b_hits_cj = [v for v in tgt_adj[c_j] if runs[v][0] == "b" and b.index(v) <= u_bidx]
                    if b_hits_cj:
                        blp = max(b_hits_cj, key=lambda v: b.index(v))
                        res = ok_a(succ_walk(b[q0], br1, succ) + [c_j] + succ_walk(blp, u, succ) + tail, f"{prefix_tag}_cj_blp_b{'_w' if allow_walk else ''}")
                        if res: return res
                    if u == b[m - 1]:
                        rm = cover_run(runs, runs[u][2] - 1)
                        if runs[rm][0] == "c" and c.index(rm) >= j0:
                            res = ok_a(succ_walk(b[q0], br1, succ) + succ_walk(c_j, rm, succ) + [u] + tail, f"{prefix_tag}_Gm_c_bm{'_w' if allow_walk else ''}")
                            if res: return res
                        elif runs[rm][0] == "a":
                            if P == 0 or a.index(rm) >= h0:
                                start_a = a[0] if P == 0 else a[h0]
                                res = ok_a(succ_walk(b[q0], b[-1], succ) + [b[0]] + succ_walk(start_a, rm, succ) + [u] + tail, f"{prefix_tag}_Gm_a_bm{'_w' if allow_walk else ''}")
                                if res: return res
                            # Theorem 2e: c_{p_c}-Sandwich path c_{p_c} -> a_u..rm -> b_m -> ...
                            c_last_E = c[info["kc_eff"] - 1]
                            if c.index(c_last_E) >= j0:
                                a_hits = [v for v in tgt_adj[c_last_E] if runs[v][0] == "a" and a.index(v) <= a.index(rm)]
                                if a_hits:
                                    au = max(a_hits, key=lambda v: a.index(v))
                                    res = ok_a(
                                        succ_walk(b[q0], br1, succ) + succ_walk(c_j, c_last_E, succ)
                                        + succ_walk(au, rm, succ) + [u] + tail,
                                        f"{prefix_tag}_Thm2e_sandwich",
                                    )
                                    if res: return res
        return None

    # === THEOREM 2: a_{k_a}-Wrap (including Lemma 2.2 U_r-c_x) ===
    res = reach_az(a_ka, wrap_tail, "Thm2_aka")
    if res: return res

    # === THEOREM 4: G_r-Direct-Access Y + Half-Length c-Trace ===
    Y = cover_run(runs, runs[c_target][1])
    if runs[Y][0] == "a":
        res = reach_az(Y, [Y] + tail_from_ct, "Thm4_Ya")
        if res: return res
    else:
        zd, c_chain = half_length_c_trace(runs, by_ch, succ, tgt_adj, info, Y)
        if runs[zd][0] == "b":
            res = ok_a(succ_walk(b[q0], zd, succ) + list(reversed(c_chain)) + tail_from_ct, "Thm4_Yc_Zb")
            if res: return res
            if b.index(zd) >= info["t_idx"]:
                res = ok_a(
                    succ_walk(b[q0], b[r - 1], succ) + succ_walk(b[info["t_idx"]], zd, succ)
                    + list(reversed(c_chain)) + tail_from_ct,
                    "Thm4_Yc_Zb_bt",
                )
                if res: return res
        else:
            res = reach_az(zd, [zd] + list(reversed(c_chain)) + tail_from_ct, "Thm4_Yc_Za")
            if res: return res

    # === THEOREM 2d/2e boundary: m_b = 1, s = 1 D_c closure ===
    if dc_idx is not None and mb == 1 and info["s"] == 1:
        v0 = c.index(dc_idx)
        if j0 <= v0 < info["kc_eff"]:
            res = ok_c(succ_walk(b[q0], br1, succ) + succ_walk(c_j, dc_idx, succ), "Thm2d_Dc_E>=j")
            if res: return res
        elif v0 >= info["kc_eff"] and dc_idx in tgt_adj[br1]:
            res = ok_c(succ_walk(b[q0], br1, succ) + [dc_idx], "Thm2d_Dc_br1")
            if res: return res
        bm = b[m - 1]
        rm = cover_run(runs, runs[bm][2] - 1)
        bm_entry = None
        if runs[rm][0] == "c" and c.index(rm) >= j0:
            bm_entry = succ_walk(b[q0], br1, succ) + succ_walk(c_j, rm, succ) + [bm]
            tag_pref = "Thm2d_Dc"
        elif runs[rm][0] == "a":
            c_last_E = c[info["kc_eff"] - 1]
            a_hits = [v for v in tgt_adj[c_last_E] if runs[v][0] == "a" and a.index(v) <= a.index(rm)]
            if a_hits:
                au = max(a_hits, key=lambda v: a.index(v))
                bm_entry = succ_walk(b[q0], br1, succ) + succ_walk(c_j, c_last_E, succ) + succ_walk(au, rm, succ) + [bm]
                tag_pref = "Thm2e_Dc"
        if bm_entry is not None and a_ka in tgt_adj[bm]:
            if v0 >= info["kc_eff"] and dc_idx in tgt_adj[a_ka]:
                res = ok_c(bm_entry + [a_ka, dc_idx], f"{tag_pref}_postE")
                if res: return res
            elif v0 < j0:
                res = ok_c(bm_entry + [a_ka, c_kc] + succ_walk(c[0], dc_idx, succ), f"{tag_pref}_<j")
                if res: return res
    return None


def suite_1_theorem_3_witness():
    print("=== SUITE 1: Theorem 3 primitive n = 113 witness (dist(D_a) = B + 4 at m_b = 1) ===")
    seq113 = [
        ("b", 1), ("c", 4), ("b", 11), ("c", 11),
        ("b", 2), ("a", 1), ("b", 3), ("a", 1), ("b", 4), ("a", 1),
        ("b", 5), ("a", 1), ("b", 6), ("a", 1), ("b", 7), ("c", 1),
        ("b", 8), ("c", 1), ("b", 9), ("c", 1), ("b", 10), ("c", 5),
        ("b", 10), ("a", 9),
    ]
    word = "".join(ch * w for ch, w in seq113)
    assert len(word) == 113 and is_primitive(word), "n=113 not primitive!"
    runs, by_ch, succ, tgt_adj, meta, k = build_column_graph(seq113)
    info = analyze_sliver2_meta(runs, by_ch, succ, tgt_adj, meta, k)
    assert info is not None and info["d_tail"] == 1 and info["end_bt"] < info["S_r"]
    assert (info["m"], info["mb"], info["P"], info["s"], info["B"]) == (2, 1, 0, 1, 12)
    b, c, a = by_ch["b"], by_ch["c"], by_ch["a"]
    q0 = info["m"]  # b_3
    dist = all_pair_distances(runs, succ, tgt_adj, b[q0])
    da_dists = [dist[u] for u in a]
    dc_dists = [dist[u] for u in c]
    assert da_dists == [12, 13, 14, 15, 16, 13], f"Unexpected a-dists: {da_dists}"
    assert dc_dists == [15, 11, 12, 13, 14, 14], f"Unexpected c-dists: {dc_dists}"

    # Cross-check directly against the published journal oracles!
    tbr, wit = load_published_oracles()
    prep = tbr["prepare"](word)
    assert prep is not None, "Published oracle prepare() rejected n=113!"
    f1, recs1, cnt1, _ = prep
    b3_lo = runs[b[q0]][1]
    a5_lo, a5_hi = runs[a[4]][1], runs[a[4]][2]
    c1_lo, c1_hi = runs[c[0]][1], runs[c[0]][2]
    recs_a5 = list(recs1)
    for idx in range(a5_lo, a5_hi):
        recs_a5[idx] = (-1, -1, -1)
    recs_c1 = list(recs1)
    for idx in range(c1_lo, c1_hi):
        recs_c1[idx] = (-1, -1, -1)
    ora_a5 = len(wit["distance"](f1, recs1, recs_a5, b3_lo))
    ora_c1 = len(wit["distance"](f1, recs1, recs_c1, b3_lo))
    assert ora_a5 == 16 == info["B"] + 4, f"Oracle a5 dist {ora_a5} != 16"
    assert ora_c1 == 15 == info["B"] + 3, f"Oracle c1 dist {ora_c1} != 15"

    # Verify Theorem 2d closes EVERY (D_a, D_c) pair on n = 113 at <= B + 3!
    for da in a:
        for dc in c:
            res = prove_sliver2_b_plus_3(runs, by_ch, succ, tgt_adj, info, q0, da, dc)
            assert res is not None and len(res[0]) <= info["B"] + 3
    print(f"  n=113 primitive verified: H={meta[:3]}, K=({k['a']},{k['b']},{k['c']}), B={info['B']}, m={info['m']}, m_b={info['mb']}, s={info['s']}")
    print(f"  Published oracle from b_3 (F-rank {b3_lo}): dist(a_5) = {ora_a5} = B + 4, dist(c_1) = {ora_c1} = B + 3")
    print(f"  All 36 (D_a, D_c) pairs constructively closed at <= B + 3 (switching to D_c at a_5 via Theorem 2d).")

    # Also cross-check Round 7 n = 226 sharpness witness under Theorem 2d (m_b = 2 closes D_a directly at <= B + 3!)
    from runpy import run_path as _rp
    r7 = _rp(str(Path(__file__).resolve().parents[1] / "sliver-two-refutation" / "verify.py"))
    seq226 = r7["build_family_pair"](3, 5, 1, 1, 24)[0]
    runs2, by_ch2, succ2, tgt2, meta2, k2 = build_column_graph(seq226)
    info2 = analyze_sliver2_meta(runs2, by_ch2, succ2, tgt2, meta2, k2)
    q0_2 = info2["m"]
    max_len_226 = 0
    for da in by_ch2["a"]:
        res = prove_sliver2_b_plus_3(runs2, by_ch2, succ2, tgt2, info2, q0_2, da, None)
        assert res is not None and len(res[0]) <= info2["B"] + 3
        max_len_226 = max(max_len_226, len(res[0]))
    print(f"  Round 7 n=226 (B={info2['B']}, m_b={info2['mb']}): all {len(by_ch2['a'])} D_a closed constructively at <= {max_len_226} = B + {max_len_226 - info2['B']}.")


def suite_2_exhaustive_n6_12():
    print("\n=== SUITE 2: Exhaustive primitive Sliver 2 verification for n = 6..12 ===")
    total_s2 = 0
    total_eq = 0
    total_2b = 0
    total_pairs = 0
    tags = defaultdict(int)
    wlast_cats = defaultdict(int)

    def gen_rle(n):
        def rec(rem, last_ch, seq, counts, rcounts):
            if rem == 0:
                if counts["a"] > 0 and counts["b"] > 0 and counts["c"] > 0:
                    if seq[-1][0] == "a" and rcounts["b"] >= max(rcounts["a"], rcounts["c"]):
                        yield seq
                return
            for ch in ("a", "b", "c"):
                if ch == last_ch:
                    continue
                if not seq and ch == "a":
                    continue
                for w in range(1, rem + 1):
                    counts[ch] += w
                    rcounts[ch] += 1
                    seq.append((ch, w))
                    yield from rec(rem - w, ch, seq, counts, rcounts)
                    seq.pop()
                    counts[ch] -= w
                    rcounts[ch] -= 1
        yield from rec(n, None, [], {"a": 0, "b": 0, "c": 0}, {"a": 0, "b": 0, "c": 0})

    for n in range(6, 13):
        s2_n = 0
        sub2b_n = 0
        for seq in gen_rle(n):
            runs, by_ch, succ, tgt_adj, meta, k = build_column_graph(seq)
            info = analyze_sliver2_meta(runs, by_ch, succ, tgt_adj, meta, k)
            if info is None or info["d_tail"] == 0:
                continue
            word = "".join(ch * w for ch, w in seq)
            if not is_primitive(word):
                continue
            s2_n += 1
            total_s2 += 1
            if info["end_bt"] == info["S_r"]:
                total_eq += 1
            if info["end_bt"] < info["S_r"]:
                sub2b_n += 1
                total_2b += 1
                cat, _, _, _ = classify_wlast(runs, by_ch, tgt_adj, info)
                wlast_cats[cat] += 1
            q0 = info["m"]
            for da in by_ch["a"]:
                res = prove_sliver2_b_plus_3(runs, by_ch, succ, tgt_adj, info, q0, da, None)
                if res is not None:
                    tags[res[1]] += 1
                    total_pairs += 1
                else:
                    for dc in by_ch["c"]:
                        res2 = prove_sliver2_b_plus_3(runs, by_ch, succ, tgt_adj, info, q0, da, dc)
                        assert res2 is not None, f"Constructive miss at n={n}: {seq}"
                        tags[res2[1]] += 1
                        total_pairs += 1
        print(f"  n={n:2d}: primitive Sliver 2 = {s2_n:4d}, strict 2B = {sub2b_n:4d} (0 constructive misses)")
    print(f"  Total n=6..12: {total_s2} primitive Sliver 2 cols ({total_eq} with end_L(b_t)=S_r, {total_2b} strict 2B), {total_pairs} targets -> 0 misses.")
    print("  Strict 2B W_last breakdown:", dict(sorted(wlast_cats.items())))


def suite_3_large_scale_constructive():
    print("\n=== SUITE 3: Large-scale constructive verification (Theorems 1, 2, 4 + Half-Length c-Trace) ===")
    rng = random.Random(20261211)
    r7 = run_path(str(Path(__file__).resolve().parents[1] / "sliver-two-refutation" / "verify.py"))
    n226 = r7["build_family_pair"](3, 5, 1, 1, 24)[0]
    n322 = r7["build_family_pair"](4, 6, 2, 2, 30)[0]
    n119 = [
        ("b", 1), ("c", 4), ("b", 14), ("c", 15), ("b", 2), ("c", 1), ("b", 3), ("c", 1),
        ("b", 4), ("c", 1), ("b", 5), ("a", 1), ("b", 6), ("a", 1), ("b", 7), ("a", 1),
        ("b", 8), ("a", 1), ("b", 10), ("c", 10), ("b", 9), ("a", 14),
    ]
    n113 = [
        ("b", 1), ("c", 4), ("b", 11), ("c", 11), ("b", 2), ("a", 1), ("b", 3), ("a", 1),
        ("b", 4), ("a", 1), ("b", 5), ("a", 1), ("b", 6), ("a", 1), ("b", 7), ("c", 1),
        ("b", 8), ("c", 1), ("b", 9), ("c", 1), ("b", 10), ("c", 5), ("b", 10), ("a", 9),
    ]

    cols_ge_sr = 0
    cols_eq_sr = 0
    cols_2b = 0
    targets_checked = 0
    prim_cols = 0
    misses_prim = 0
    misses_all = 0
    max_proof_exc = -99
    tags = defaultdict(int)
    wlast_cats = defaultdict(int)
    hl_traces_checked = 0
    hl_max_d = 0

    def check_col(seq):
        nonlocal cols_ge_sr, cols_eq_sr, cols_2b, targets_checked, prim_cols
        nonlocal misses_prim, misses_all, max_proof_exc, hl_traces_checked, hl_max_d
        seq = normalize(seq)
        runs, by_ch, succ, tgt_adj, meta, k = build_column_graph(seq)
        if k["b"] < max(k["a"], k["c"]) or k["a"] == 0 or k["c"] == 0:
            return
        info = analyze_sliver2_meta(runs, by_ch, succ, tgt_adj, meta, k)
        if info is None or info["d_tail"] == 0:
            return
        word = "".join(ch * w for ch, w in seq)
        prim = is_primitive(word)
        if prim:
            prim_cols += 1
        q0 = info["m"]
        B = info["B"]
        if info["end_bt"] >= info["S_r"]:
            cols_ge_sr += 1
            if info["end_bt"] == info["S_r"]:
                cols_eq_sr += 1
            for da in by_ch["a"]:
                res = prove_sliver2_b_plus_3(runs, by_ch, succ, tgt_adj, info, q0, da, None)
                assert res is not None and len(res[0]) <= B + 2
                tags[res[1]] += 1
                targets_checked += 1
            return

        cols_2b += 1
        cat, _, _, _ = classify_wlast(runs, by_ch, tgt_adj, info)
        wlast_cats[cat] += 1

        # Explicitly exercise Lemma 4.1 (Half-Length c-Trace) on every c_y in G_r!
        br1 = by_ch["b"][info["r"]]
        for ci in by_ch["c"]:
            if info["end_br"] <= runs[ci][3] < runs[br1][3]:
                zd, c_chain = half_length_c_trace(runs, by_ch, succ, tgt_adj, info, ci)
                hl_traces_checked += 1
                hl_max_d = max(hl_max_d, len(c_chain) - 1)

        for da in by_ch["a"]:
            res = prove_sliver2_b_plus_3(runs, by_ch, succ, tgt_adj, info, q0, da, None)
            if res is not None:
                tags[res[1]] += 1
                max_proof_exc = max(max_proof_exc, len(res[0]) - B)
                targets_checked += 1
            else:
                for dc in by_ch["c"]:
                    res2 = prove_sliver2_b_plus_3(runs, by_ch, succ, tgt_adj, info, q0, da, dc)
                    targets_checked += 1
                    if res2 is not None:
                        tags[res2[1]] += 1
                        max_proof_exc = max(max_proof_exc, len(res2[0]) - B)
                    else:
                        misses_all += 1
                        if prim:
                            misses_prim += 1

    # 1. All seed witnesses and mutated families
    for sd in (n226, n322, n119, n113):
        check_col(sd)
    for sd in (n226, n322, n119, n113):
        for _ in range(50):
            cur = list(sd)
            for _ in range(60):
                cand = list(cur)
                op = rng.random()
                if op < 0.72:
                    i = rng.randrange(len(cand))
                    ch, w = cand[i]
                    cand[i] = (ch, max(1, w + rng.randint(-6, 8)))
                elif op < 0.88:
                    idxs = [i for i, (ch, _) in enumerate(cand) if ch != "b"]
                    if idxs:
                        i = rng.choice(idxs)
                        ch, w = cand[i]
                        cand[i] = ("a" if ch == "c" else "c", w)
                else:
                    i = rng.randrange(len(cand))
                    cand.insert(i, (rng.choice(["a", "c"]), rng.randint(1, 10)))
                check_col(cand)
                if rng.random() < 0.4:
                    cur = normalize(cand)

    # 2. Broad random Sliver 2 generator (m=1..6, m_b=1..5, s=1..4, P>=0, multi-run gaps)
    for _ in range(35000):
        m = rng.randint(1, 6)
        kb_p = rng.randint(2, 12)
        kb = m + kb_p
        P_pos = rng.random() < 0.35
        seq = []
        if P_pos:
            g0 = rng.randint(1, 4)
            for t in range(g0):
                seq.append(("c" if t % 2 == 0 else "a", rng.randint(1, 15)))
        for i in range(1, kb + 1):
            w_b = rng.choice([1, 2, rng.randint(1, 35)]) if i <= m else rng.randint(1, 18)
            seq.append(("b", w_b))
            if i < kb:
                n_g = 1 if rng.random() < 0.6 else rng.randint(2, 3)
                last_ch = None
                for _ in range(n_g):
                    ch = rng.choice(["a", "c"]) if last_ch is None else ("c" if last_ch == "a" else "a")
                    seq.append((ch, rng.choice([1, 2, rng.randint(1, 20)])))
                    last_ch = ch
            else:
                n_s = rng.choice([1, 1, 2, 3, 4])
                chs = [("a" if (n_s - 1 - t) % 2 == 0 else "c") for t in range(n_s)]
                for ch in chs:
                    seq.append((ch, rng.randint(1, 20)))
        check_col(seq)

    assert misses_prim == 0, f"Found {misses_prim} primitive constructive misses!"
    print(f"  Checked {cols_ge_sr + cols_2b} Sliver 2 cols ({prim_cols} primitive; {cols_ge_sr} with end_bt>=S_r incl. {cols_eq_sr} exact =; {cols_2b} strict 2B)")
    print(f"  Targets constructively verified: {targets_checked}, max proof excess: {max_proof_exc:+d}, primitive misses: {misses_prim}, non-primitive misses: {misses_all - misses_prim}")
    print(f"  Half-Length c-Trace Lemma verified on {hl_traces_checked} (col, c_y) pairs (max d = {hl_max_d}, 0 invariant violations)")
    print("  Strict 2B W_last regime counts:")
    for k_, v_ in sorted(wlast_cats.items(), key=lambda x: -x[1]):
        print(f"    {k_:24s}: {v_}")
    print("  Top constructive proof branches:")
    for k_, v_ in sorted(tags.items(), key=lambda x: -x[1])[:15]:
        print(f"    {k_:28s}: {v_}")


def suite_4_residual_regime_audit():
    print("\n=== SUITE 4: Dedicated adversarial hill-climbing inside the 3 residual regimes ===")
    rng = random.Random(314159)
    r7 = run_path(str(Path(__file__).resolve().parents[1] / "sliver-two-refutation" / "verify.py"))
    n226 = r7["build_family_pair"](3, 5, 1, 1, 24)[0]
    seeds = [
        [("b", 1), ("c", 8), ("b", 1), ("c", 8), ("b", 20), ("a", 25)] + n226[4:],
        [("b", 1), ("c", 5), ("b", 1), ("c", 10), ("b", 24), ("c", 2), ("b", 24), ("c", 25)] + n226[4:],
        [("b", 1), ("c", 25), ("b", 20), ("c", 20)] + n226[4:],
        [("c", 15), ("b", 1), ("c", 10), ("b", 1), ("a", 12), ("b", 20), ("c", 20)] + n226[4:],
        n226,
    ]
    targets = ["Res1_bell_cj_miss", "Res2_bm_multi", "Res3_c<j", "Res4_a<h"]
    stats = defaultdict(lambda: [0, -99, -99, -99, 0])  # [count, max_sac, max_da, max_dc, ge4_count]

    def eval_col(seq):
        seq = normalize(seq)
        runs, by_ch, succ, tgt_adj, meta, k = build_column_graph(seq)
        if k["b"] < max(k["a"], k["c"]) or k["a"] == 0 or k["c"] == 0:
            return None
        info = analyze_sliver2_meta(runs, by_ch, succ, tgt_adj, meta, k)
        if info is None or info["d_tail"] == 0 or info["end_bt"] >= info["S_r"]:
            return None
        cat, _, _, _ = classify_wlast(runs, by_ch, tgt_adj, info)
        q0 = info["m"]
        B = info["B"]
        dist = all_pair_distances(runs, succ, tgt_adj, by_ch["b"][q0])
        mda = max(dist[u] - B for u in by_ch["a"])
        mdc = max(dist[u] - B for u in by_ch["c"])
        sac = min(mda, mdc)
        rec = stats[cat]
        rec[0] += 1
        rec[1] = max(rec[1], sac)
        rec[2] = max(rec[2], mda)
        rec[3] = max(rec[3], mdc)
        if sac >= 4:
            rec[4] += 1
        return cat, sac, mda, mdc

    for target_cat in targets:
        for _ in range(55):
            cur = list(rng.choice(seeds))
            sc0 = eval_col(cur)
            cur_v = (sc0[1] + (6 if sc0[0] == target_cat else 0)) if sc0 else -99
            for _ in range(120):
                cand = list(cur)
                op = rng.random()
                if op < 0.72:
                    i = rng.randrange(len(cand))
                    ch, w = cand[i]
                    cand[i] = (ch, max(1, w + rng.choice([-12, -6, -3, -2, -1, 1, 2, 3, 6, 12, 20])))
                elif op < 0.88:
                    idxs = [i for i, (ch, _) in enumerate(cand) if ch != "b"]
                    if idxs:
                        i = rng.choice(idxs)
                        ch, w = cand[i]
                        cand[i] = ("a" if ch == "c" else "c", w)
                else:
                    i = rng.randrange(min(10, len(cand)))
                    cand.insert(i, (rng.choice(["a", "b", "c"]), rng.randint(1, 15)))
                sc = eval_col(cand)
                if sc is None:
                    continue
                v = sc[1] + (6 if sc[0] == target_cat else 0) + 0.2 * sc[2]
                if v >= cur_v or rng.random() < 0.08:
                    cur = normalize(cand)
                    cur_v = v

    total_ge4 = sum(r[4] for r in stats.values())
    assert total_ge4 == 0, f"Found {total_ge4} instances with sac >= 4!"
    for cat, (cnt, msac, mda, mdc, ge4) in sorted(stats.items()):
        print(f"  {cat:22s}: cols={cnt:5d}  max_sac={msac:+d}  max_da={mda:+d}  max_dc={mdc:+d}  sac>=4: {ge4}")
    print(f"  Total adversarial audit: {sum(r[0] for r in stats.values())} strict-2B cols, 0 instances with min(D_a, D_c) >= B + 4.")


if __name__ == "__main__":
    suite_1_theorem_3_witness()
    suite_2_exhaustive_n6_12()
    suite_3_large_scale_constructive()
    suite_4_residual_regime_audit()
    print("\nALL SUITES PASSED.")
