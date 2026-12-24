"""Checks for complete and partial period histories of binary words (journal note, 6 December 2026).

Run:  python3 docs/journal/2026-12-05-algebra-of-computational-structures/period_history_checks.py

Standard library only; about a minute. P_i denotes the exact period set of the prefix of length i.
"""

import itertools


def periods(w):
    return frozenset(
        p for p in range(1, len(w) + 1) if all(w[i] == w[i + p] for i in range(len(w) - p))
    )


def words(n):
    return ("".join(t) for t in itertools.product("ab", repeat=n))


def history(w):
    return tuple(periods(w[:i]) for i in range(1, len(w) + 1))


def reconstruct(H):
    """First letter a; letter i equals the first exactly when i-1 is a period of the length-i prefix."""
    w = "a"
    for i in range(2, len(H) + 1):
        w += "a" if (i - 1) in H[i - 1] else "b"
    return w


SWAP = str.maketrans("ab", "ba")


def canon(w):
    return min(w, w.translate(SWAP))


def check_complete(max_n=12):
    for n in range(1, max_n + 1):
        for w in words(n):
            assert reconstruct(history(w)) == canon(w)
    return max_n


def check_local_vs_global(max_n=9):
    real = {n: {periods(w) for w in words(n)} for n in range(1, max_n + 2)}
    trans = {
        n: {(periods(w), periods(w + c)) for w in words(n) for c in "ab"}
        for n in range(1, max_n + 1)
    }
    rows, layer = [], [(P,) for P in real[1]]
    for n in range(1, max_n + 1):
        bad = [H for H in layer if history(reconstruct(H)) != H]
        rows.append((n, len(layer), len(layer) - len(bad), len(bad)))
        layer = [H + (Q,) for H in layer for Q in real[n + 1] if (H[-1], Q) in trans[n]]
    dot = (frozenset({1}), frozenset({1, 2}), frozenset({3}), frozenset({3, 4}), frozenset({4, 5}))
    assert all(P in real[i + 1] for i, P in enumerate(dot))
    assert all((dot[i], dot[i + 1]) in trans[i + 1] for i in range(4))
    assert history(reconstruct(dot)) != dot and reconstruct(dot) == "aabaa"
    return rows


def check_single_omission_family(max_n=40):
    """For 2 <= k <= n, u and v agree on every P_i with i != k but are different words."""
    for n in range(2, max_n + 1):
        for k in range(2, n + 1):
            u, v = (
                ("a" * n, "a" * (n - 1) + "b")
                if k == n
                else ("a" * k + "b" * (n - k), "a" * (k - 1) + "b" * (n - k + 1))
            )
            assert canon(u) != canon(v)
            assert periods(u[:k]) != periods(v[:k])
            assert all(periods(u[:i]) == periods(v[:i]) for i in range(1, n + 1) if i != k)
    return max_n


def check_minimum_observations(max_n=12):
    out = []
    for n in range(2, max_n + 1):
        W = sorted({canon(w) for w in words(n)})
        H = {w: history(w) for w in W}
        for k in range(1, n + 1):
            hits = [
                S
                for S in itertools.combinations(range(1, n + 1), k)
                if len({tuple(H[w][i - 1] for i in S) for w in W}) == len(W)
            ]
            if hits:
                break
        out.append((n, len(W), len({H[w][-1] for w in W}), k, hits))
        assert k == n - 1 and hits == [tuple(range(2, n + 1))]
    return out


if __name__ == "__main__":
    print("complete histories determine the word up to swapping a and b: n <=", check_complete())
    print("n  locally-consistent  realisable  unrealisable")
    for row in check_local_vs_global():
        print("%d  %d  %d  %d" % row)
    print(
        "single-omission witnesses a^k b^(n-k) / a^(k-1) b^(n-k+1): n <=",
        check_single_omission_family(),
    )
    print("n  words-up-to-swap  distinct-final-period-sets  minimum-observations  minimum-sets")
    for n, nw, nf, k, hits in check_minimum_observations():
        print(n, nw, nf, k, hits)
