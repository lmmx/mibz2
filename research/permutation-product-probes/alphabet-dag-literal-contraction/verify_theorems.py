#!/usr/bin/env python3
"""Exhaustive small-instance verification for:
1. Co-lexicographic (reverse-word) monotonicity theorem of Psi_m (generalizing LiteralMonotone.lean).
2. Alphabet-DAG literal-chain contraction (dagOrderElim, dagOrderElimLitIn), including bounded
   chain cap K and descending-rho single-pass pull resolution, on periodic, multi-cycle, and
   general BWT columns and arbitrary subsets S.
"""
from __future__ import annotations
import itertools
import random


def build_lf_psi(L: tuple[int, ...]) -> tuple[list[int], list[int]]:
    n = len(L)
    order = sorted(range(n), key=lambda i: (L[i], i))
    # LF[pos] = rank in F-order, so LF[order[r]] = r
    lf = [0] * n
    psi = order[:]
    for r, pos in enumerate(order):
        lf[pos] = r
    return lf, psi


def first_return_fwd(L: tuple[int, ...], S: set[int]) -> tuple[dict[int, int], dict[int, tuple[int, ...]]]:
    _, psi = build_lf_psi(L)
    psi_m: dict[int, int] = {}
    words: dict[int, tuple[int, ...]] = {}
    for x in S:
        r = psi[x]
        w = [L[r]]
        while r not in S:
            r = psi[r]
            w.append(L[r])
        psi_m[x] = r
        words[x] = tuple(w)
    return psi_m, words


def f_col(L: tuple[int, ...]) -> list[int]:
    return sorted(L)


def lf_pow(lf: list[int], x: int, steps: int) -> int:
    for _ in range(steps):
        x = lf[x]
    return x


def check_colex_on(L: tuple[int, ...], S: set[int]) -> int:
    lf, _ = build_lf_psi(L)
    psi_m, words = first_return_fwd(L, S)
    F = f_col(L)
    xs = sorted(S)
    pairs = 0
    for i in range(len(xs)):
        for j in range(i + 1, len(xs)):
            k, kp = xs[i], xs[j]
            if F[k] != F[kp]:
                continue
            pairs += 1
            wk, wkp = words[k], words[kp]
            rk, rkp = wk[::-1], wkp[::-1]
            ml = min(len(rk), len(rkp))
            diff = None
            for d in range(ml):
                if rk[d] != rkp[d]:
                    diff = d
                    break
            if diff is not None:
                # Exact co-lex LF-iterate theorem:
                # LF^{d+1}(Psi_m(k)) < LF^{d+1}(Psi_m(kp)) <-> rev(w_k)[d] < rev(w_kp)[d]
                assert (lf_pow(lf, psi_m[k], diff + 1) < lf_pow(lf, psi_m[kp], diff + 1)) == (rk[diff] < rkp[diff]), (
                    f"Co-lex LF^{diff+1} violation: L={L} S={S} k={k} kp={kp} wk={wk} wkp={wkp}"
                )
                if diff == 0:
                    assert (L[psi_m[k]] < L[psi_m[kp]]) == (wk[-1] < wkp[-1])
            elif len(rk) == len(rkp):
                # Generalized LiteralMonotone: equal return word (ANY length!) -> strictly monotone in BOTH Psi_m and LF(Psi_m)!
                assert psi_m[k] < psi_m[kp], (
                    f"Equal-word descent: L={L} S={S} k={k} kp={kp} w={wk}"
                )
                assert lf[psi_m[k]] < lf[psi_m[kp]], (
                    f"Equal-word LF descent: L={L} S={S} k={k} kp={kp} w={wk}"
                )
    return pairs


def dag_contract_pull(
    L: tuple[int, ...],
    S: set[int],
    mark: int,
    rho: list[int],
    lit_in_only: bool,
    max_k: int,
) -> tuple[dict[int, int], dict[int, tuple[int, ...]], set[int]]:
    lf, psi = build_lf_psi(L)
    psi_m, words = first_return_fwd(L, S)
    F = f_col(L)
    lf_m = {v: k for k, v in psi_m.items()}

    def is_fwd_lit(x: int) -> bool:
        return len(words[x]) == 1

    def is_bwd_lit(x: int) -> bool:
        return len(words[lf_m[x]]) == 1

    target = dict(psi_m)
    out_word = dict(words)
    del_hops = {x: 0 for x in S}
    del_elig = {x: False for x in S}
    gone: set[int] = set()

    # Order alphabet descending by rho
    alpha_desc = sorted(range(len(rho)), key=lambda a: rho[a], reverse=True)
    for b in alpha_desc:
        bucket = [u for u in sorted(S) if F[u] == b]
        for u in bucket:
            if not is_fwd_lit(u):
                continue
            v = psi_m[u]
            if (
                del_elig[v]
                and rho[b] < rho[F[v]]
                and del_hops[v] < max_k
            ):
                target[u] = target[v]
                out_word[u] = out_word[u] + out_word[v]
                del_hops[u] = del_hops[v] + 1
                gone.add(v)
            if (
                u != mark
                and (not lit_in_only or is_bwd_lit(u))
                and del_hops[u] < max_k
            ):
                del_elig[u] = True

    if not lit_in_only:
        for u in sorted(S):
            if is_fwd_lit(u):
                continue
            v = psi_m[u]
            if (
                del_elig[v]
                and v not in gone
                and rho[L[v]] < rho[F[v]]
                and del_hops[v] < max_k
            ):
                target[u] = target[v]
                out_word[u] = out_word[u] + out_word[v]
                del_hops[u] = del_hops[v] + 1
                gone.add(v)

    surv = S - gone
    assert mark in surv
    # Check cycle-hitting and exact emitted tour from EVERY surviving start row (handles multi-cycle!)
    for s in surv:
        assert target[s] in surv
        ref_bytes: list[int] = []
        cur = s
        while True:
            ref_bytes.extend(words[cur])
            cur = psi_m[cur]
            if cur == s:
                break
        got_bytes: list[int] = []
        cur = s
        steps = 0
        while True:
            assert del_hops[cur] <= max_k
            got_bytes.extend(out_word[cur])
            cur = target[cur]
            steps += 1
            if cur == s:
                break
            assert steps <= len(surv)
        assert got_bytes == ref_bytes, f"Mismatch L={L} S={S} s={s} rho={rho}"
    return target, out_word, surv


def main() -> None:
    # 1. Exhaustive co-lex check over ALL columns for (alpha=2, n<=7), (alpha=3, n<=6), (alpha=4, n<=5)
    total_pairs = 0
    total_cases = 0
    for alpha, max_n in [(2, 7), (3, 6), (4, 5)]:
        for n in range(1, max_n + 1):
            for L in itertools.product(range(alpha), repeat=n):
                for mask in range(1, 1 << n):
                    S = {i for i in range(n) if (mask >> i) & 1}
                    total_pairs += check_colex_on(L, S)
                    total_cases += 1
    print(f"Co-lex theorem: PASS ({total_cases} (L, S) cases, {total_pairs} same-F pairs, 0 violations)")

    # 2. Check DAG contraction (all-in & lit-in, K=1,2,3,inf) over all L for (alpha=3, n<=5)
    #    and 1500 random larger instances (n=6..14, alpha=2..6, arbitrary S and rho).
    dag_cases = 0
    for L in itertools.product(range(3), repeat=5):
        for mask in range(1, 1 << 5):
            S = {i for i in range(5) if (mask >> i) & 1}
            mark = min(S)
            for rho in ([0, 1, 2], [2, 0, 1]):
                for lit_in in (False, True):
                    for max_k in (1, 2, 99):
                        dag_contract_pull(L, S, mark, rho, lit_in, max_k)
                        dag_cases += 1
    rng = random.Random(20261223)
    for _ in range(1500):
        alpha = rng.randint(2, 6)
        n = rng.randint(4, 14)
        L = tuple(rng.randrange(alpha) for _ in range(n))
        S = {i for i in range(n) if rng.random() < 0.7}
        if not S:
            S = {0}
        mark = rng.choice(list(S))
        rho = list(range(alpha))
        rng.shuffle(rho)
        for lit_in in (False, True):
            for max_k in (1, 2, 3, 99):
                dag_contract_pull(L, S, mark, rho, lit_in, max_k)
                dag_cases += 1
    print(f"Alphabet-DAG contraction: PASS ({dag_cases} cases incl. multi-cycle & arbitrary S/rho/K, 0 violations)")

    # 3. Sharpness counterexamples for co-lex proper-suffix case!
    # Find minimal (L, S, k, kp) where rev(w_k) is a strict prefix of rev(w_kp) and Psi_m descends vs ascends
    found_asc = found_desc = None
    for n in range(3, 8):
        for L in itertools.product(range(2), repeat=n):
            F = f_col(L)
            for mask in range(1, 1 << n):
                S = {i for i in range(n) if (mask >> i) & 1}
                psi_m, words = first_return_fwd(L, S)
                xs = sorted(S)
                for i in range(len(xs)):
                    for j in range(i + 1, len(xs)):
                        k, kp = xs[i], xs[j]
                        if F[k] != F[kp]:
                            continue
                        rk, rkp = words[k][::-1], words[kp][::-1]
                        if len(rk) < len(rkp) and rkp[:len(rk)] == rk:
                            if psi_m[k] < psi_m[kp] and found_asc is None:
                                found_asc = (L, S, k, kp, words[k], words[kp], psi_m[k], psi_m[kp])
                            if psi_m[k] > psi_m[kp] and found_desc is None:
                                found_desc = (L, S, k, kp, words[k], words[kp], psi_m[k], psi_m[kp])
            if found_asc and found_desc:
                break
        if found_asc and found_desc:
            break
    print(f"Proper-suffix witness (asc ): {found_asc}")
    print(f"Proper-suffix witness (desc): {found_desc}")


if __name__ == "__main__":
    main()
