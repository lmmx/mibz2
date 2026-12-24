"""Independent check: depth-one canonical columns plus the ordered interval tree determine every
canonical column of the context family (journal: depth-one-columns-and-context-family-reconstruction.md).

Run:  python3 docs/journal/2026-12-05-algebra-of-computational-structures/depth_one_reconstruction_check.py [--max-n N]

Standard library only. Primitive cyclic words over {a,b,c} and {a,b,c,d}. Direct columns come from
spelling every excursion; reconstructed columns use only (i) the depth-one canonical column of the
first-letter section C containing W, and (ii) W's row interval.
"""

import argparse, itertools


def rot_sort(T):
    n = len(T)
    TT = T + T
    return sorted(range(n), key=lambda i: TT[i : i + n])


def primitive(S):
    n = len(S)
    return not any(n % p == 0 and S == S[:p] * (n // p) for p in range(1, n))


def occs(T, w):
    n = len(T)
    TT = T + T
    return [i for i in range(n) if TT[i : i + len(w)] == w]


def family(T):
    """{row interval (tuple of rows): (representative context, canonical column)} by direct spelling."""
    n = len(T)
    TT = T + T
    SA = rot_sort(T)
    rank = {p: r for r, p in enumerate(SA)}
    secs = {}
    for p in range(n):
        for L in range(1, n + 1):
            w = TT[p : p + L]
            secs.setdefault(tuple(sorted(rank[q] for q in occs(T, w))), w)
    fam = {}
    for rows, w in secs.items():
        o = occs(T, w)
        k = len(o)
        R = [TT[o[j] : o[j] + ((o[(j + 1) % k] - o[j]) % n or n)] for j in range(k)]
        code = {r: i for i, r in enumerate(sorted(set(R), key=lambda r: r + w))}
        order = sorted(range(k), key=lambda j: rank[o[j]])
        fam[rows] = (w, tuple(code[R[(j - 1) % k]] for j in order))
    return fam


def reconstruct(LC, C_rows, W_rows):
    """Canonical column at W from the canonical column LC at C (rows C_rows, in order) and W's rows."""
    k = len(LC)
    # LF of the derived column (stable standardisation), and F = sorted LC (each row's outgoing code)
    order = sorted(range(k), key=lambda i: (LC[i], i))
    lf = [0] * k
    for dest, src in enumerate(order):
        lf[src] = dest
    F = sorted(LC)
    psi = [0] * k
    for i in range(k):
        psi[lf[i]] = i  # forward successor among C-rows
    pos = {r: i for i, r in enumerate(C_rows)}
    Wl = [pos[r] for r in W_rows]
    Ws = set(Wl)
    seq = {}
    for i in Wl:  # forward excursion to W as a sequence of C-codes
        s = [F[i]]
        j = psi[i]
        while j not in Ws:
            s.append(F[j])
            j = psi[j]
        seq[i] = tuple(s)
    codes, last, c = {}, None, -1  # equality classes are contiguous in row order
    for i in Wl:
        if seq[i] != last:
            c += 1
            last = seq[i]
        codes[i] = c
    out = []
    for i in Wl:  # previous W-visit by induced backward routing
        j = lf[i]
        while j not in Ws:
            j = lf[j]
        out.append(codes[j])
    return tuple(out)


def check(alph, n):
    texts = cols = bad = 0
    for t in itertools.product(alph, repeat=n):
        T = "".join(t)
        if len(set(T)) < len(alph) or not primitive(T) or T != min(T[i:] + T[:i] for i in range(n)):
            continue
        fam = family(T)
        texts += 1
        first = {rows: col for rows, (w, col) in fam.items() if len(w) == 1}
        for rows, (w, col) in fam.items():
            C = next(c for c in first if set(rows) <= set(c))
            cols += 1
            bad += reconstruct(first[C], C, rows) != col
    return texts, cols, bad


def local_cycle(T, c):
    n = len(T)
    SA = rot_sort(T)
    rank = {p: r for r, p in enumerate(SA)}
    rows = sorted(rank[p] for p in range(n) if T[p] == c)
    loc = {r: i for i, r in enumerate(rows)}
    seq = [loc[rank[p]] for p in range(n) if T[p] == c]
    i = seq.index(0)
    return tuple(seq[i:] + seq[:i])


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--max-n", type=int, default=9)
    a = ap.parse_args()
    tot = [0, 0, 0]
    for alph, top in (("abc", a.max_n), ("abcd", min(a.max_n, 8))):
        for n in range(len(alph), top + 1):
            r = check(alph, n)
            tot = [x + y for x, y in zip(tot, r)]
            print(f"{alph} n={n}: {r[0]} necklaces, {r[1]} columns, {r[2]} mismatches")
    print("total", tot)
    assert tot[2] == 0
    # columns are finer than local first-return permutations
    for T in ("aacbac", "abacac"):
        fam = family(T)
        print(
            T,
            "cycles",
            {c: local_cycle(T, c) for c in "abc"},
            "column at a",
            "".join(map(str, next(col for (w, col) in fam.values() if w == "a"))),
        )
