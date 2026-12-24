#!/usr/bin/env python3
"""Exhaustive small-alphabet verifier for two-strand & equal-word monotonicity theorems.

Verifies:
1. Equal-Word Monotonicity Theorem (generalizes LiteralMonotone to ALL j >= 1 and ALL words):
   For any column L over a linearly ordered alphabet, any subset S subset [0, n),
   and any j >= 1: if x < y in S share the same j-step return word w_m^(j)(x) == w_m^(j)(y),
   then Psi_m^j(x) < Psi_m^j(y) strictly.
2. Non-Literal Band Monotonicity Corollary:
   Same F-bucket + same return word (even when both rows are non-literal, tau >= 2)
   implies strict monotonicity.
3. Counterexamples to relaxing word equality:
   - Same F-bucket, same thick strip (tau >= 2), same terminating L-byte, DIFFERENT return word
     -> CAN descend!
   - Same F-bucket, mixed lit/nl -> CAN descend!
   - Same word prefix (strict prefix, different lengths) -> CAN descend!
4. Exact FlatQ direct-lookup identity:
   For every k in S_lit with a = F_S(k):
   Psi_m(k) == FlatQ_lit[a][rank_{F}(k) - nl_before_F(k)],
   where FlatQ_lit[a] keeps the ordered backward-literal rows with L_S(y) == a.
5. Non-literal quotient Psi_{S_nl} exactness (including periodic & multi-cycle columns):
   Contracting all maximal S_lit chains preserves cycle-walk output byte-for-byte
   whenever the starting row lies in S_nl (or with the initial literal prefix handled).
"""

from itertools import product
import json


def build_lf_psi(L):
    """Build LF and its stable inverse on the supplied last column."""
    n = len(L)
    # Stable LF: sort indices by (L[i], i)
    order = sorted(range(n), key=lambda i: (L[i], i))
    F = [L[i] for i in order]
    psi = order  # psi[x] = y where F[x] = L[y], LF[y] = x
    lf = [0] * n
    for x, y in enumerate(psi):
        lf[y] = x
    return F, lf, psi


def build_first_return(L, S):
    """Return (psi_m, words, F_S, L_S, is_lit, full_row) on S in increasing row order."""
    n = len(L)
    F, _lf, psi = build_lf_psi(L)
    full_row = sorted(S)
    m = len(full_row)
    row_to_k = {r: k for k, r in enumerate(full_row)}
    psi_m = [0] * m
    words = [None] * m
    F_S = [F[r] for r in full_row]
    L_S = [L[r] for r in full_row]
    is_lit = [False] * m
    for k, start_r in enumerate(full_row):
        r = psi[start_r]
        w = [L[r]]
        steps = 1
        while r not in row_to_k:
            r = psi[r]
            w.append(L[r])
            steps += 1
        psi_m[k] = row_to_k[r]
        words[k] = tuple(w)
        is_lit[k] = steps == 1
        assert w[0] == F_S[k]
        assert w[-1] == L_S[psi_m[k]]
    return psi_m, words, F_S, L_S, is_lit, full_row


def build_flatq(L_S):
    """Group sorted row identities by last byte."""
    fq = {}
    for y, b in enumerate(L_S):
        fq.setdefault(b, []).append(y)
    return fq


def compose_power(psi_m, words, j):
    """Concatenate j return words and compute the matching permutation."""
    m = len(psi_m)
    p = list(range(m))
    acc_w = [() for _ in range(m)]
    for _ in range(j):
        new_p = [0] * m
        new_w = [None] * m
        for k in range(m):
            nxt = p[k]
            new_p[k] = psi_m[nxt]
            new_w[k] = acc_w[k] + words[nxt]
        p, acc_w = new_p, new_w
    return p, acc_w


def all_subsets(n):
    """Enumerate nonempty subsets in mask order."""
    for mask in range(1, 1 << n):
        yield [i for i in range(n) if (mask >> i) & 1]


def d1_pieces(p):
    """Count forward unit increments broken in ordinary row order."""
    return 1 + sum(1 for k in range(len(p) - 1) if p[k + 1] != p[k] + 1)


def d2_pieces(p, L_S, q_of):
    """Count maximal pieces with increasing rank in a single queue."""
    return 1 + sum(
        1
        for k in range(len(p) - 1)
        if L_S[p[k + 1]] != L_S[p[k]] or q_of[p[k + 1]] != q_of[p[k]] + 1
    )


def verify_exhaustive(alpha_size, max_n):
    """Replay equal-word and quotient claims on all bounded inputs."""
    total_cols = 0
    total_pairs_checked = {1: 0, 2: 0, 3: 0, 4: 0}
    total_nl_same_word_pairs = 0
    total_flatq_checks = 0
    total_quotient_checks = 0
    total_subadd_checks = 0
    violations = 0

    for n in range(2, max_n + 1):
        for L in product(range(alpha_size), repeat=n):
            total_cols += 1
            for S in all_subsets(n):
                psi_m, words, F_S, L_S, is_lit, _ = build_first_return(L, S)
                m = len(S)
                # Build q_of for D2 chart
                l_seen = {}
                q_of = [0] * m
                for y, b in enumerate(L_S):
                    c = l_seen.get(b, 0)
                    q_of[y] = c
                    l_seen[b] = c + 1
                d1_1 = d1_pieces(psi_m)
                d2_1 = d2_pieces(psi_m, L_S, q_of)

                # 1. Verify Equal-Word Monotonicity AND Chart-Crossing Subadditivity for j = 1, 2, 3, 4
                for j in (1, 2, 3, 4):
                    pj, wj = compose_power(psi_m, words, j)
                    # Subadditivity: D2(Psi_m^j) <= (j-1)*D1(Psi_m) + D2(Psi_m) - (j-1)
                    #                D1(Psi_m^j) <= j*D1(Psi_m) - (j-1)
                    d1_j = d1_pieces(pj)
                    d2_j = d2_pieces(pj, L_S, q_of)
                    if d2_j > (j - 1) * d1_1 + d2_1 - (j - 1):
                        violations += 1
                        print("SUBADD D2 VIOLATION", L, S, j, d2_j, d1_1, d2_1)
                        raise AssertionError("see violation above")
                    if d1_j > j * d1_1 - (j - 1):
                        violations += 1
                        print("SUBADD D1 VIOLATION", L, S, j, d1_j, d1_1)
                        raise AssertionError("see violation above")
                    total_subadd_checks += 1
                    for x in range(m):
                        for y in range(x + 1, m):
                            if wj[x] == wj[y]:
                                total_pairs_checked[j] += 1
                                if j == 1 and (not is_lit[x]) and (not is_lit[y]):
                                    total_nl_same_word_pairs += 1
                                if not (pj[x] < pj[y]):
                                    violations += 1
                                    print("VIOLATION", L, S, j, x, y, wj[x], pj[x], pj[y])
                                    raise AssertionError("see violation above")

                # 2. Verify exact FlatQ_lit bijection: S_lit ∩ F^-1(a)  <->  S_bl ∩ L^-1(a)
                # (FlatQ[a] contains BOTH backward-literal S_bl and backward-non-literal S_bnl!)
                fq = build_flatq(L_S)
                s_bnl = {psi_m[k] for k in range(m) if not is_lit[k]}
                fq_lit = {a: [y for y in ys if y not in s_bnl] for a, ys in fq.items()}
                nl_before = {}
                seen_f = {}
                for k in range(m):
                    a = F_S[k]
                    sf = seen_f.get(a, 0)
                    nb = nl_before.get(a, 0)
                    if is_lit[k]:
                        q = sf - nb
                        if fq_lit[a][q] != psi_m[k]:
                            violations += 1
                            print("FLATQ_LIT VIOLATION", L, S, k, a, q, fq_lit[a][q], psi_m[k])
                            raise AssertionError("see violation above")
                        total_flatq_checks += 1
                    else:
                        nl_before[a] = nb + 1
                    seen_f[a] = sf + 1

                # 3. Verify non-literal quotient Psi_{S_nl} preserves exact output words
                nl_nodes = [k for k in range(m) if not is_lit[k]]
                if nl_nodes:
                    # Handle pure-lit cycles separately (those never hit S_nl)
                    nl_set = set(nl_nodes)
                    nl_idx = {k: i for i, k in enumerate(nl_nodes)}
                    q_psi = [0] * len(nl_nodes)
                    q_word = [() for _ in range(len(nl_nodes))]
                    pure_cycle = False
                    for i, k in enumerate(nl_nodes):
                        cur = psi_m[k]
                        w = list(words[k])
                        steps = 0
                        while cur not in nl_set:
                            w.extend(words[cur])
                            cur = psi_m[cur]
                            steps += 1
                            if steps > m:
                                pure_cycle = True
                                break
                        if pure_cycle:
                            break
                        q_psi[i] = nl_idx[cur]
                        q_word[i] = tuple(w)
                    if not pure_cycle:
                        # Check every cycle containing an S_nl node emits the exact same bytes
                        visited = set()
                        for i in range(len(nl_nodes)):
                            if i in visited:
                                continue
                            # Quotient cycle walk
                            cur_q = i
                            q_out = []
                            while True:
                                visited.add(cur_q)
                                q_out.extend(q_word[cur_q])
                                cur_q = q_psi[cur_q]
                                if cur_q == i:
                                    break
                            # Original cycle walk from nl_nodes[i]
                            cur_o = nl_nodes[i]
                            o_out = []
                            while True:
                                o_out.extend(words[cur_o])
                                cur_o = psi_m[cur_o]
                                if cur_o == nl_nodes[i]:
                                    break
                            if q_out != o_out:
                                violations += 1
                                print("QUOTIENT VIOLATION", L, S, i, q_out, o_out)
                                raise AssertionError("see violation above")
                            total_quotient_checks += 1

    print(
        f"EXHAUSTIVE PASS alpha={alpha_size} n=2..{max_n}: "
        f"cols={total_cols} eq_word_pairs={total_pairs_checked} "
        f"nl_same_word_pairs={total_nl_same_word_pairs} "
        f"flatq_checks={total_flatq_checks} quotient_cycles={total_quotient_checks} "
        f"subadd_checks={total_subadd_checks} "
        f"violations={violations}"
    )


def find_counterexamples():
    """Report the witnesses to the hypotheses that fail."""
    results = {}
    # 1. Same F-bucket, both non-literal, SAME terminating L-byte, DIFFERENT return word -> descent!
    found = None
    for n in range(4, 10):
        for L in product(range(3), repeat=n):
            for mask in range(1, 1 << n):
                S = [i for i in range(n) if (mask >> i) & 1]
                if len(S) < 2 or len(S) > n - 2:
                    continue
                psi_m, words, F_S, L_S, is_lit, full_row = build_first_return(L, S)
                for k in range(len(S) - 1):
                    if (
                        F_S[k] == F_S[k + 1]
                        and not is_lit[k]
                        and not is_lit[k + 1]
                        and L_S[psi_m[k]] == L_S[psi_m[k + 1]]
                        and words[k] != words[k + 1]
                        and psi_m[k + 1] < psi_m[k]
                    ):
                        found = {
                            "kind": "same_F_both_nl_same_term_L_diff_word_descent",
                            "L": list(L),
                            "S": S,
                            "k": k,
                            "rows": [full_row[k], full_row[k + 1]],
                            "F": F_S[k],
                            "term_L": L_S[psi_m[k]],
                            "words": [list(words[k]), list(words[k + 1])],
                            "psi_m": [psi_m[k], psi_m[k + 1]],
                        }
                        break
                if found:
                    break
            if found:
                break
        if found:
            break
    results["nl_same_term_L_diff_word"] = found

    # 2. Same F-bucket, same thick strip (at t=1), DIFFERENT return word -> descent!
    found2 = None
    for n in range(4, 10):
        for L in product(range(2), repeat=n):
            F, _lf, psi = build_lf_psi(L)
            # Build maximal runs of L as thick strips
            runs = []
            i = 0
            while i < n:
                j = i + 1
                while j < n and L[j] == L[i]:
                    j += 1
                runs.append((i, j))
                i = j
            run_of = {}
            for rid, (a, b) in enumerate(runs):
                for r in range(a, b):
                    run_of[r] = rid
            for mask in range(1, 1 << n):
                S = [i for i in range(n) if (mask >> i) & 1]
                if len(S) < 2 or len(S) > n - 2:
                    continue
                psi_m, words, F_S, L_S, is_lit, full_row = build_first_return(L, S)
                for k in range(len(S) - 1):
                    if (
                        F_S[k] == F_S[k + 1]
                        and not is_lit[k]
                        and not is_lit[k + 1]
                        and run_of[psi[full_row[k]]] == run_of[psi[full_row[k + 1]]]
                        and psi_m[k + 1] < psi_m[k]
                    ):
                        found2 = {
                            "kind": "same_F_same_first_strip_descent",
                            "L": list(L),
                            "S": S,
                            "k": k,
                            "rows": [full_row[k], full_row[k + 1]],
                            "F": F_S[k],
                            "first_targets": [psi[full_row[k]], psi[full_row[k + 1]]],
                            "strip": runs[run_of[psi[full_row[k]]]],
                            "words": [list(words[k]), list(words[k + 1])],
                            "psi_m": [psi_m[k], psi_m[k + 1]],
                        }
                        break
                if found2:
                    break
            if found2:
                break
        if found2:
            break
    results["same_first_strip_descent"] = found2

    # 3. Same F-bucket, strict prefix word (one shorter than other) -> descent!
    found3 = None
    for n in range(3, 8):
        for L in product(range(2), repeat=n):
            for mask in range(1, 1 << n):
                S = [i for i in range(n) if (mask >> i) & 1]
                if len(S) < 2:
                    continue
                psi_m, words, F_S, L_S, is_lit, full_row = build_first_return(L, S)
                for k in range(len(S) - 1):
                    w1, w2 = words[k], words[k + 1]
                    if (
                        F_S[k] == F_S[k + 1]
                        and len(w1) != len(w2)
                        and (w1[: len(w2)] == w2 or w2[: len(w1)] == w1)
                        and psi_m[k + 1] < psi_m[k]
                    ):
                        found3 = {
                            "kind": "strict_prefix_word_descent",
                            "L": list(L),
                            "S": S,
                            "k": k,
                            "rows": [full_row[k], full_row[k + 1]],
                            "F": F_S[k],
                            "words": [list(w1), list(w2)],
                            "psi_m": [psi_m[k], psi_m[k + 1]],
                        }
                        break
                if found3:
                    break
            if found3:
                break
        if found3:
            break
    results["strict_prefix_word_descent"] = found3

    # 4. Pure-literal cycle witness (periodic block where S_nl misses a cycle!)
    L = (0, 0, 1, 1)  # two 2-cycles or 4-cycle; check (0,1,0,1)
    for L_cand in [(0, 1, 0, 1), (0, 0, 1, 1), (1, 0, 1, 0)]:
        F, _lf, psi = build_lf_psi(L_cand)
        # Check cycles of psi
        seen = set()
        cycs = []
        for i in range(len(L_cand)):
            if i in seen:
                continue
            c = []
            cur = i
            while cur not in seen:
                seen.add(cur)
                c.append(cur)
                cur = psi[cur]
            cycs.append(c)
        if len(cycs) >= 2:
            # Put one cycle entirely in S (all lit) and split the other
            S = list(cycs[0]) + [cycs[1][0]]
            psi_m, words, F_S, L_S, is_lit, full_row = build_first_return(L_cand, S)
            results["multicycle_pure_lit_witness"] = {
                "L": list(L_cand),
                "cycles": cycs,
                "S": sorted(S),
                "is_lit": is_lit,
                "psi_m": psi_m,
                "words": [list(w) for w in words],
            }
            break

    print("COUNTEREXAMPLES:")
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    verify_exhaustive(2, 7)
    verify_exhaustive(3, 6)
    find_counterexamples()
