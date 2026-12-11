"""Constructive verifier for Round 9 Sliver 2 residual-closure theorems
(answering 2026-12-11-2015-seat-c-sliver-two-b-plus-3#1):

  - Theorem 1 (G_m-Tail Impossibility Lemma & Complete W_last = b_m Closure):
      Proves c_{<= R_m} >= a_{after} >= A_{>= G_r} > c_{< j} for R_m in G_m covering
      hi_F(b_m) - 1, proving R_m = c_x (x < j) and c_j after R_m = a_x are both
      algebraically impossible (so start_L(c_j) < hi_F(b_m) always), and extending
      Theorem 2e to all P >= 0 (both Case A and Case B via u >= i + 1 >= t + 2) and
      all multi-run G_m with c_{p_c} before b_m.
  - Theorem 2 (Universal c_{>= j}-Escape & Negative-Shift b-Descent):
      (a) Proves |[a(E), A - A_{>= G_r})| + |[lo_F(b_{m+1}), start_L(b_{m+1}))| =
          c_{eff} - A_{>= G_r} < c_{>= j} strictly, forcing some c_u (j <= u <= p_c)
          into Good Zone I (U_r, closed by Lemma 2.2), Zone II ([0, a(E)), closing
          W_last = a_x even for x < h whenever v <= x), or Zone III ([A, hi_F(b_m))).
      (b) Proves every b_k (1 <= k <= m) starting >= A has start_L(b_k) in [A, hi_F(b_{k-1})),
          so Negative-Shift b-Descent reaches some b_{k_*} starting < A in <= m - 1 steps
          with <= m total b-vertices in b_{k_0} -> ... -> b_{k_*} -> ... -> b_ell.
  - Theorem 3 (W_last = b_ell Closure: j = 2, E-Backward b-Chain & ell = m - 1):
      (a) Unconditionally closes j = 2 (s = 1) for all W_last = b_ell (1 <= ell < m) in 3 lines.
      (b) Proves G_k cannot cover hi_F(b_k) - 1 for k < m (Delta_{k+1} < 0), forcing
          R_g in G_{ell^*} with ell^* >= ell + 1 (so R_g in G_m when ell = m - 1).
      (c) Uses the m_b + sigma' dichotomy + Half-Length c-Trace to close R_g = c_{>= j}
          and (R_g = a_x, c_j -> a_{<= x}) across all m, ell, d, sigma', P >= 0.
  - Theorem 4 (Exact Structural Reductions for Res 3 and Res 4):
      (a) In Res 3 (W_last = c_x, x < j) with P = 0 and w(c_x) <= w(a_{k_a}), the
          immediately preceding run N_prev in E \\ F_bad either directly overlaps F(a_{k_a})
          or covers a_{k_a - 1} with s <= p_c - 2 (closing at <= B + 3; and w(c_x) <= w(a_{k_a})
          is automatic whenever s = 1, G_r = {c_y}, c_y = c_{k_c}).
      (b) In Res 4 (W_last = a_x, P > 0, x < h), w(a_x) <= P - a(G_0) = c(G_0); whenever
          c_j not in G_0, w(a_x) <= c_{< j} < A_{>= G_r} strictly, forcing the immediately
          preceding non-a run N_prev to overlap U_r (and F(a_{k_a}) whenever w(a_x) < w(a_{k_a})).

Pure Python 3, zero external dependencies. Run:
    python3 -B verify.py
"""
from collections import defaultdict
from pathlib import Path
from runpy import run_path
import random


# Reuse exact graph / Sliver 2 primitives from Round 8 verifier
R8 = run_path(str(Path(__file__).resolve().parents[1] / "sliver-two-b-plus-3" / "verify.py"))
is_primitive = R8["is_primitive"]
normalize = R8["normalize"]
build_column_graph = R8["build_column_graph"]
verify_path = R8["verify_path"]
all_pair_distances = R8["all_pair_distances"]
succ_walk = R8["succ_walk"]
analyze_sliver2_meta = R8["analyze_sliver2_meta"]
cover_run = R8["cover_run"]
half_length_c_trace = R8["half_length_c_trace"]


def backward_b_chain_top(runs, b_idx_run):
    """Theorem 3b: trace backward from hi_F(b_ell) - 1 inside E until hitting an a- or c-run R_g."""
    cur = b_idx_run
    chain = [cur]
    while True:
        cov = cover_run(runs, runs[cur][2] - 1)
        if runs[cov][0] != "b":
            return cov, chain
        chain.append(cov)
        cur = cov


def check_round9_invariants(runs, by_ch, succ, tgt_adj, info):
    """Explicitly assert all 5 Round 9 structural theorems on a strict-2B column (end_bt < S_r)."""
    b, c, a = by_ch["b"], by_ch["c"], by_ch["a"]
    m, r, A, Pm1 = info["m"], info["r"], info["A"], info["Pm1"]
    br1 = b[r]
    c_j = min((u for u in tgt_adj[br1] if runs[u][0] == "c"), key=lambda u: c.index(u))
    j0 = c.index(c_j)
    a_off_b1 = [u for u in tgt_adj[b[0]] if runs[u][0] == "a"]
    h0 = a.index(min(a_off_b1, key=lambda u: a.index(u))) if a_off_b1 else 0
    c_lt_j = sum(runs[c[i]][2] - runs[c[i]][1] for i in range(j0))

    # 1. Theorem 1 (G_m-Tail Impossibility Lemma): c_{<= R_m} >= a_{after} >= A_{>= G_r} > c_{< j}
    bm = b[m - 1]
    rm = cover_run(runs, runs[bm][2] - 1)
    c_le_rm = sum(runs[ci][2] - runs[ci][1] for ci in c[:info["kc_eff"]] if runs[ci][3] <= runs[rm][3])
    a_after = sum(runs[ai][2] - runs[ai][1] for ai in a[info["ka_eff"]:])
    assert c_le_rm >= a_after >= info["a_ge_gr"] > c_lt_j, "Theorem 1 G_m-Tail Impossibility failed!"
    if runs[rm][0] == "c":
        assert c.index(rm) >= j0, "R_m = c_x with x < j occurred!"
    assert runs[c_j][3] < runs[bm][2], "start_L(c_j) >= hi_F(b_m) occurred!"

    # 2. Theorem 2a (Universal c_{>= j}-Escape): at least one c_u (u >= j) hits Zone I, II, or III
    a_E = sum(runs[ai][2] - runs[ai][1] for ai in a[:info["ka_eff"]])
    U_lo = A - info["a_ge_gr"]
    hi_bm = runs[bm][2]
    hit_I = any(runs[ci][3] < A and runs[ci][3] + (runs[ci][2] - runs[ci][1]) > U_lo for ci in c[j0:info["kc_eff"]])
    hit_II = any(runs[ci][3] < a_E for ci in c[j0:info["kc_eff"]])
    hit_III = any(runs[ci][3] < hi_bm and runs[ci][3] + (runs[ci][2] - runs[ci][1]) > A for ci in c[j0:info["kc_eff"]])
    assert hit_I or hit_II or hit_III, "Theorem 2a Universal c_{>= j}-Escape failed!"

    # 3. Theorem 2b (Negative-Shift b-Descent): every b_k (k <= m) starting >= A offers some b_{k'} (k' < k)
    desc_cnt = 0
    for ki in range(m):
        bk = b[ki]
        if runs[bk][3] >= A:
            earlier = [v for v in tgt_adj[bk] if runs[v][0] == "b" and b.index(v) < ki]
            assert earlier, f"Theorem 2b Negative-Shift b-Descent failed at k={ki+1}!"
            desc_cnt += 1

    # 4. Theorem 3b (G_k cannot cover hi_F(b_k) - 1 for k < m): for ell = m - 1, R_g lies in G_m
    if m >= 2:
        rg_prev, _ = backward_b_chain_top(runs, b[m - 2])
        bm_end = runs[bm][3] + (runs[bm][2] - runs[bm][1])
        assert bm_end <= runs[rg_prev][3] < Pm1, "Theorem 3b ell = m - 1 R_g not in G_m!"

    # 5. Theorem 4b (Res 4 width bound): if W_last = a_x (P > 0, x < h, not in G_0), w(a_x) <= c(G_0)
    wlast = cover_run(runs, A - 1)
    if runs[wlast][0] == "a" and info["P"] > 0 and a.index(wlast) < h0:
        c_g0 = sum(runs[ci][2] - runs[ci][1] for ci in c if runs[ci][3] < info["P"])
        w_ax = runs[wlast][2] - runs[wlast][1]
        assert w_ax <= c_g0, f"Theorem 4b failed: w(a_x)={w_ax} > c(G_0)={c_g0}"
        if runs[c_j][3] >= info["P"]:
            assert w_ax < info["a_ge_gr"], "Theorem 4b strict U_r bound failed!"
            n_prev = wlast - 1
            assert runs[n_prev][0] in ("b", "c")
            assert runs[n_prev][3] + (runs[n_prev][2] - runs[n_prev][1]) > U_lo

    return desc_cnt, hit_I, hit_II, hit_III


def classify_round9_formal(runs, by_ch, tgt_adj, info):
    """Classify strict-2B column under the upgraded Round 9 formally proved theorems."""
    b, c, a = by_ch["b"], by_ch["c"], by_ch["a"]
    br1 = b[info["r"]]
    c_j = min((u for u in tgt_adj[br1] if runs[u][0] == "c"), key=lambda u: c.index(u))
    j0 = c.index(c_j)
    if j0 == 0:
        return "CLOSED_j=1"
    U_lo = info["A"] - info["a_ge_gr"]
    if any(runs[ci][3] < info["A"] and runs[ci][3] + (runs[ci][2] - runs[ci][1]) > U_lo for ci in c[j0:info["kc_eff"]]):
        return "CLOSED_L2.2_Ur_cx"
    a_off_b1 = [u for u in tgt_adj[b[0]] if runs[u][0] == "a"]
    h0 = a.index(min(a_off_b1, key=lambda u: a.index(u))) if a_off_b1 else 0
    wlast = cover_run(runs, info["A"] - 1)
    wch = runs[wlast][0]

    if wch == "c":
        if c.index(wlast) >= j0:
            return "CLOSED_R8_Thm2a_c>=j"
        w_cx = runs[wlast][2] - runs[wlast][1]
        w_aka = runs[a[-1]][2] - runs[a[-1]][1]
        if info["P"] == 0 and w_cx <= w_aka:
            return "CLOSED_R9_Thm4a_Res3_w<=aka"
        return "RES_3_c<j_wide"

    if wch == "a":
        if info["P"] == 0 or a.index(wlast) >= h0:
            return "CLOSED_R8_Thm2b_a>=h"
        if any(runs[v][0] == "a" and a.index(v) <= a.index(wlast) for ci in c[j0:info["kc_eff"]] for v in tgt_adj[ci]):
            return "CLOSED_R9_Thm2a_ZoneII_a<h"
        return "RES_4_a<h"

    ell = b.index(wlast) + 1
    if ell == 1 and info["m"] >= 2:
        return "CLOSED_R8_Thm2c_b1"
    if ell == info["m"]:
        rm = cover_run(runs, runs[wlast][2] - 1)
        if runs[rm][0] == "c":
            return "CLOSED_R8_Thm2d_bm_c>=j"
        if info["P"] == 0 or a.index(rm) >= h0:
            c_last = c[info["kc_eff"] - 1]
            if runs[c_last][3] < runs[wlast][3] or info["sigma_prime"] >= 2 or j0 < info["kc_eff"] - 1:
                return "CLOSED_R9_Thm1_bm_Rm=a"
        return "RES_2_bm_rare"

    # 2 <= ell < m
    if j0 == 1:
        return "CLOSED_R9_Thm3a_bell_j=2"
    if any(runs[v][0] == "b" and b.index(v) < ell for v in tgt_adj[c_j]):
        return "CLOSED_R8_Thm4a_bell_cj_b"
    rg, _ = backward_b_chain_top(runs, wlast)
    if runs[rg][0] == "c" and c.index(rg) >= j0:
        return "CLOSED_R9_Thm3b_bell_Rg=c>=j"
    if runs[rg][0] == "a" and any(runs[v][0] == "a" and a.index(v) <= a.index(rg) for v in tgt_adj[c_j]):
        return "CLOSED_R9_Thm3b_bell_cj_a"
    return f"RES_1_bell_Rg={runs[rg][0]}"


def prove_round9_b_plus_3(runs, by_ch, succ, tgt_adj, info, q0, da_idx, dc_idx=None):
    """Upgraded zero-BFS constructive prover including Round 9 E-backward b-chain,
    Negative-Shift b-Descent, Zone II a_v <= wlast, and Res 3/4 N_prev paths."""
    # First run Round 8 constructive prover (Theorems 1, 2, 4)
    res = R8["prove_sliver2_b_plus_3"](runs, by_ch, succ, tgt_adj, info, q0, da_idx, dc_idx)
    if res is not None:
        return res

    # Round 9 additional constructive paths (strict 2B)
    b, c, a = by_ch["b"], by_ch["c"], by_ch["a"]
    B = info["B"]
    m, r, P, Pm1, A = info["m"], info["r"], info["P"], info["Pm1"], info["A"]
    br1 = b[r]
    c_j = min((u for u in tgt_adj[br1] if runs[u][0] == "c"), key=lambda u: c.index(u))
    j0 = c.index(c_j)
    r_star = cover_run(runs, runs[da_idx][1])
    if runs[r_star][0] == "c":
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
    a_ka, c_kc = a[-1], c[-1]
    wrap_tail = [a_ka, c_kc] + succ_walk(c[0], c_target, succ) + tail_from_ct[1:]

    def ok_a(path, tag):
        if len(path) <= B + 3:
            verify_path(path, b[q0], succ, tgt_adj, {da_idx})
            return path, tag
        return None

    # E-backward b-chain & Negative-Shift b-Descent for W_last = b_ell
    wlast = cover_run(runs, A - 1)
    if runs[wlast][0] == "b":
        rg, bchain = backward_b_chain_top(runs, wlast)
        b_back = list(reversed(bchain))
        if runs[rg][0] == "c" and c.index(rg) >= j0:
            res = ok_a(succ_walk(b[q0], br1, succ) + succ_walk(c_j, rg, succ) + b_back + wrap_tail, "R9_Thm3b_Rg=c")
            if res:
                return res
        elif runs[rg][0] == "a":
            for ci in c[j0:info["kc_eff"]]:
                ah = [v for v in tgt_adj[ci] if runs[v][0] == "a" and a.index(v) <= a.index(rg)]
                if ah:
                    av = max(ah, key=lambda v: a.index(v))
                    res = ok_a(
                        succ_walk(b[q0], br1, succ) + succ_walk(c_j, ci, succ)
                        + succ_walk(av, rg, succ) + b_back + wrap_tail,
                        "R9_Thm3b_Rg=a",
                    )
                    if res:
                        return res
        # Negative-Shift b-Descent from any c_u (u >= j) in Good Zone III
        ell0 = b.index(wlast)
        for ci in c[j0:info["kc_eff"]]:
            for bk in [v for v in tgt_adj[ci] if runs[v][0] == "b" and b.index(v) < m]:
                desc = [bk]
                cur = bk
                while b.index(cur) > ell0:
                    if wlast in tgt_adj[cur]:
                        desc.append(wlast)
                        cur = wlast
                        break
                    earlier = [v for v in tgt_adj[cur] if runs[v][0] == "b" and b.index(v) < b.index(cur)]
                    cur = max(earlier, key=lambda v: b.index(v))
                    desc.append(cur)
                if b.index(cur) < ell0:
                    desc = desc + succ_walk(cur, wlast, succ)[1:]
                res = ok_a(succ_walk(b[q0], br1, succ) + succ_walk(c_j, ci, succ) + desc + wrap_tail, "R9_Thm2b_b_desc")
                if res:
                    return res
    elif runs[wlast][0] == "a":
        # Theorem 2a Zone II: c_j..c_u -> a_v..wlast -> a_{k_a}
        for ci in c[j0:info["kc_eff"]]:
            ah = [v for v in tgt_adj[ci] if runs[v][0] == "a" and a.index(v) <= a.index(wlast)]
            if ah:
                av = max(ah, key=lambda v: a.index(v))
                res = ok_a(
                    succ_walk(b[q0], br1, succ) + succ_walk(c_j, ci, succ)
                    + succ_walk(av, wlast, succ) + wrap_tail,
                    "R9_Thm2a_ZoneII",
                )
                if res:
                    return res
    return None


def suite_1_exhaustive_n6_12():
    print("=== SUITE 1: Exhaustive primitive n = 6..12 (all 5 Round 9 invariants + formal coverage + 0 misses) ===")
    total_2b = 0
    total_desc = 0
    total_targets = 0
    cats = defaultdict(int)

    def gen_rle(n):
        def rec(rem, last_ch, seq, counts, rcounts):
            if rem == 0:
                if counts["a"] > 0 and counts["b"] > 0 and counts["c"] > 0:
                    if seq[-1][0] == "a" and rcounts["b"] >= max(rcounts["a"], rcounts["c"]):
                        yield seq
                return
            for ch in ("a", "b", "c"):
                if ch == last_ch or (not seq and ch == "a"):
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
        for seq in gen_rle(n):
            runs, by_ch, succ, tgt_adj, meta, k = build_column_graph(seq)
            info = analyze_sliver2_meta(runs, by_ch, succ, tgt_adj, meta, k)
            if info is None or info["d_tail"] == 0 or info["end_bt"] >= info["S_r"]:
                continue
            if not is_primitive("".join(ch * w for ch, w in seq)):
                continue
            total_2b += 1
            dc, _, _, _ = check_round9_invariants(runs, by_ch, succ, tgt_adj, info)
            total_desc += dc
            cats[classify_round9_formal(runs, by_ch, tgt_adj, info)] += 1
            q0 = info["m"]
            for da in by_ch["a"]:
                res = prove_round9_b_plus_3(runs, by_ch, succ, tgt_adj, info, q0, da, None)
                if res is not None:
                    total_targets += 1
                else:
                    for dc_run in by_ch["c"]:
                        res2 = prove_round9_b_plus_3(runs, by_ch, succ, tgt_adj, info, q0, da, dc_run)
                        assert res2 is not None, f"Miss at n={n}: {seq}"
                        total_targets += 1

    closed = sum(v for k_, v in cats.items() if k_.startswith("CLOSED"))
    print(f"  All {total_2b} exhaustive primitive strict-2B cols (n=6..12): 0 invariant violations ({total_desc} post-A b_k descents), {total_targets} targets -> 0 misses.")
    print(f"  Formal theorem coverage (n=6..12): {closed}/{total_2b} ({100*closed/total_2b:.2f}%)")
    for k_, v_ in sorted(cats.items(), key=lambda x: -x[1]):
        print(f"    {k_:30s}: {v_:4d}")


def suite_2_large_scale_invariants_and_coverage():
    print("\n=== SUITE 2: Large-scale 60,000-trial invariant, coverage & zero-BFS verification ===")
    rng = random.Random(99999)
    total_2b = 0
    prim_2b = 0
    total_desc = 0
    total_targets = 0
    max_exc = -99
    cats = defaultdict(int)
    zone_counts = defaultdict(int)

    for _ in range(60000):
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
        seq = normalize(seq)
        runs, by_ch, succ, tgt_adj, meta, k = build_column_graph(seq)
        if k["b"] < max(k["a"], k["c"]) or k["a"] == 0 or k["c"] == 0:
            continue
        info = analyze_sliver2_meta(runs, by_ch, succ, tgt_adj, meta, k)
        if info is None or info["d_tail"] == 0 or info["end_bt"] >= info["S_r"]:
            continue
        total_2b += 1
        if is_primitive("".join(ch * w for ch, w in seq)):
            prim_2b += 1
        dc, h1, h2, h3 = check_round9_invariants(runs, by_ch, succ, tgt_adj, info)
        total_desc += dc
        zone_counts[(h1, h2, h3)] += 1
        cats[classify_round9_formal(runs, by_ch, tgt_adj, info)] += 1
        q0 = info["m"]
        B = info["B"]
        for da in by_ch["a"]:
            res = prove_round9_b_plus_3(runs, by_ch, succ, tgt_adj, info, q0, da, None)
            if res is not None:
                max_exc = max(max_exc, len(res[0]) - B)
                total_targets += 1
            else:
                for dc_run in by_ch["c"]:
                    res2 = prove_round9_b_plus_3(runs, by_ch, succ, tgt_adj, info, q0, da, dc_run)
                    assert res2 is not None, f"Constructive miss on {seq}"
                    max_exc = max(max_exc, len(res2[0]) - B)
                    total_targets += 1

    closed = sum(v for k_, v in cats.items() if k_.startswith("CLOSED"))
    left = total_2b - closed
    print(f"  Strict-2B cols checked: {total_2b} ({prim_2b} primitive), {total_targets} targets -> 0 misses (max proof exc = {max_exc:+d}).")
    print(f"  All 5 Round 9 structural invariants: 0 violations ({total_desc} post-A b_k descents verified).")
    print(f"  Formal theorem coverage: {closed}/{total_2b} ({100*closed/total_2b:.2f}%), formal residual: {left}/{total_2b} ({100*left/total_2b:.2f}%).")
    for k_, v_ in sorted(cats.items(), key=lambda x: -x[1]):
        print(f"    {k_:30s}: {v_:5d}")


def suite_3_adversarial_1_8_pct_audit():
    print("\n=== SUITE 3: Dedicated adversarial hill-climbing locked onto the remaining 1.8% residual ===")
    rng = random.Random(20261212)
    r7 = run_path(str(Path(__file__).resolve().parents[1] / "sliver-two-refutation" / "verify.py"))
    n226 = r7["build_family_pair"](3, 5, 1, 1, 24)[0]
    seeds = [
        [("b", 1), ("c", 4), ("b", 1), ("c", 4), ("b", 1), ("c", 4), ("b", 20), ("a", 10), ("b", 5), ("a", 10)] + n226[4:],
        [("b", 1), ("c", 20), ("b", 16), ("c", 20)] + n226[4:],
        [("c", 12), ("b", 1), ("c", 6), ("b", 1), ("a", 10), ("b", 18), ("c", 18)] + n226[4:],
        [("b", 1), ("c", 5), ("b", 1), ("c", 10), ("b", 24), ("c", 2), ("b", 24), ("c", 25)] + n226[4:],
        n226,
    ]
    targets = ["RES_1_bell_Rg=a", "RES_1_bell_Rg=c", "RES_3_c<j_wide", "RES_4_a<h", "RES_2_bm_rare"]
    stats = defaultdict(lambda: [0, -99, -99, -99, 0])

    def eval_col(seq):
        seq = normalize(seq)
        runs, by_ch, succ, tgt_adj, meta, k = build_column_graph(seq)
        if k["b"] < max(k["a"], k["c"]) or k["a"] == 0 or k["c"] == 0:
            return None
        info = analyze_sliver2_meta(runs, by_ch, succ, tgt_adj, meta, k)
        if info is None or info["d_tail"] == 0 or info["end_bt"] >= info["S_r"]:
            return None
        check_round9_invariants(runs, by_ch, succ, tgt_adj, info)
        cat = classify_round9_formal(runs, by_ch, tgt_adj, info)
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
        for _ in range(50):
            cur = list(rng.choice(seeds))
            sc0 = eval_col(cur)
            cur_v = (sc0[1] + (7 if sc0[0] == target_cat else 0)) if sc0 else -99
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
                    i = rng.randrange(min(12, len(cand)))
                    cand.insert(i, (rng.choice(["a", "b", "c"]), rng.randint(1, 15)))
                sc = eval_col(cand)
                if sc is None:
                    continue
                v = sc[1] + (7 if sc[0] == target_cat else 0) + 0.2 * sc[2]
                if v >= cur_v or rng.random() < 0.08:
                    cur = normalize(cand)
                    cur_v = v

    total_ge4 = sum(r[4] for r in stats.values())
    assert total_ge4 == 0, f"Found {total_ge4} instances with sac >= 4!"
    for cat, (cnt, msac, mda, mdc, ge4) in sorted(stats.items()):
        print(f"  {cat:30s}: cols={cnt:5d}  max_sac={msac:+d}  max_da={mda:+d}  max_dc={mdc:+d}  sac>=4: {ge4}")
    print(f"  Total adversarial audit: {sum(r[0] for r in stats.values())} strict-2B cols, 0 invariant violations, 0 instances with min(D_a, D_c) >= B + 4.")


if __name__ == "__main__":
    suite_1_exhaustive_n6_12()
    suite_2_large_scale_invariants_and_coverage()
    suite_3_adversarial_1_8_pct_audit()
    print("\nALL SUITES PASSED.")
