"""Q1: derived-column run boundaries are the first non-top occurrences of w in the Phi-phrases.

Independent of LF and of the pair map: for each primitive cyclic text T, sort its rotations
directly (SA), define Phi on text positions by Phi(SA[y]) = SA[y-1] for y >= 1, split the cyclic
text into phrases at the copy breaks T[q-1] != T[Phi(q)-1] (the r-index sampling rule; inside a
phrase Phi is then a constant shift, asserted), and compare
  (a) phrase starts with L-run boundaries (one per irreducible pair),
  (b) for every occurring w with 1 <= |w| <= 3, the pair (y-1, y) at the first position of each
      phrase whose row y lies strictly inside I(w) (lo < y < hi),
with the derived-column boundaries computed directly from backward return words.

Usage: python3 check_phi_phrases.py NMAX_BINARY NMAX_TERNARY
"""

import itertools
import sys


def primitive(t):
    n = len(t)
    return all(t != t[k:] + t[:k] for k in range(1, n) if n % k == 0)


def check(t):
    n = len(t)
    sa = sorted(range(n), key=lambda s: t[s:] + t[:s])
    row = [0] * n
    for y, s in enumerate(sa):
        row[s] = y
    L = [t[(s - 1) % n] for s in sa]
    phi = [None] * n
    for y in range(1, n):
        phi[sa[y]] = sa[y - 1]
    # A phrase breaks before q exactly where the copy breaks: T[q-1] != T[Phi(q)-1] (the
    # r-index sampling rule). cont(q): q continues the phrase of q-1.
    def cont(q):
        return phi[q] is not None and t[(q - 1) % n] == t[(phi[q] - 1) % n]
    starts = [q for q in range(n) if phi[q] is not None and not cont(q)]
    # Lemma: inside a phrase Phi is a constant shift (and never undefined).
    for q in range(n):
        if cont(q):
            p = (q - 1) % n
            assert phi[p] is not None and phi[q] == (phi[p] + 1) % n, (t, q)
    # Coincidental shifts exist: Phi constant across q-1 -> q although the copy breaks.
    coincidental = sum(1 for q in range(n)
                       if phi[q] is not None and not cont(q) and phi[(q - 1) % n] is not None
                       and phi[q] == (phi[(q - 1) % n] + 1) % n)
    # (a) phrase starts <-> L-run boundaries (pairs (y-1, y) with L[y-1] != L[y]).
    irreducible = {y for y in range(1, n) if L[y - 1] != L[y]}
    from_phrases = {row[q] for q in starts}
    assert from_phrases == irreducible, (t, sorted(from_phrases), sorted(irreducible))
    # Phrase id of every position with phi defined.
    pid = [None] * n
    for k, q0 in enumerate(starts):
        q = q0
        while True:
            pid[q] = k
            q = (q + 1) % n
            if phi[q] is None or not cont(q):
                break
    lens = [0] * len(starts)
    for q in range(n):
        if pid[q] is not None:
            lens[pid[q]] += 1
    assert sum(lens) == n - 1
    cases = bounds = 0
    words = set()
    for m in (1, 2, 3):
        for s in range(n):
            words.add((t + t)[s:s + m] if m <= n else None)
    for w in words:
        if w is None:
            continue
        rows = [y for y in range(n) if (t[sa[y]:] + t[:sa[y]]).startswith(w)]
        lo, hi = rows[0], rows[-1] + 1
        assert rows == list(range(lo, hi))
        # Direct: backward return word of each row in I.
        def beta(y):
            s = sa[y]
            out = []
            k = 1
            while True:
                out.append(t[(s - k) % n])
                if lo <= row[(s - k) % n] < hi:
                    return tuple(out)
                k += 1
        direct = {y for y in range(lo + 1, hi) if beta(y - 1) != beta(y)}
        # Phrases: first inner position of each phrase, walking from the phrase start.
        via = set()
        for k, q0 in enumerate(starts):
            q = q0
            for _ in range(lens[k]):
                if lo < row[q] < hi:
                    via.add(row[q])
                    break
                q = (q + 1) % n
        assert via == direct, (t, w, sorted(via), sorted(direct))
        cases += 1
        bounds += len(direct)
    return cases, bounds, len(starts), coincidental


def main():
    nb, nt = int(sys.argv[1]), int(sys.argv[2])
    for alpha, nmax in (("ab", nb), ("abc", nt)):
        texts = cases = bounds = phrases = coinc = 0
        for n in range(2, nmax + 1):
            for tup in itertools.product(alpha, repeat=n):
                t = "".join(tup)
                if not primitive(t):
                    continue
                c, b, p, co = check(t)
                coinc += co
                texts += 1
                cases += c
                bounds += b
                phrases += p
        print(f"alphabet {{{','.join(alpha)}}} n<={nmax}: primitive texts {texts}, "
              f"cases (T,w) {cases}, boundaries {bounds}, phrases {phrases}, "
              f"coincidental constant-shift breaks {coinc}, failures 0")


if __name__ == "__main__":
    main()
