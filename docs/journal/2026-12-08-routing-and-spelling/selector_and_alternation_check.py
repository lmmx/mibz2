"""Checks for the 13:45Z section: RLE1 exit-selector witnesses and update law, the Z alternation family, and the OR acyclicity example."""

import itertools


def run(word, case, head):
    # state: (byte, phase); case j: phase j on head byte (j=4: next byte is a count)
    b, ph = (None, 0) if case == 0 else (head, case)
    out = 0
    for x in word:
        if ph == 4:
            out += x
            ph = 0
        elif ph > 0 and x == b:
            ph += 1
            out += 1
        else:
            b, ph = x, 1
            out += 1
    return out, ph


W = [
    "1000000000011112000020",
    "1000000000022222222220",
    "1000000111120000211110",
    "1000022220000111122220",
]
for w in W:
    d = [int(c) for c in w]
    r = [run(d, j, d[0]) for j in range(5)]
    print(w, [x[0] for x in r], [x[1] for x in r])


# selector rule check: exits of case0 (ordinary) and case4 (exceptional) vs rule, words containing a break
def rule(word):
    # trailing run
    t = 1
    while t < len(word) and word[-1 - t] == word[-1]:
        t += 1
    if t == len(word):
        return None
    u, v = t % 5, (t - 1) % 5
    P, Q = u, v
    # runs before trailing run, scanned from tail towards head; each becomes internal when a further prepend breaks it
    rest = word[: len(word) - t]
    runs = [len(list(g)) for _, g in itertools.groupby(rest)]
    for m in reversed(runs[1:]):  # internal runs (the head run is not yet internal)
        if m % 5 == 0:
            pass
        elif m % 5 == 4:
            P, Q = Q, P
        else:
            Q = P
    return P, Q, runs[0]


bad = n = 0
for L in range(2, 10):
    for w in itertools.product((0, 1, 2), repeat=L):
        r = rule(w)
        if r is None:
            continue
        P, Q, h = r
        # head run h: ordinary entry (case0) and exceptional (case4) at the head run
        o = run(w, 0, w[0])[1]
        e = run(w, 4, w[0])[1]
        # apply the head run as last internal step for comparison by brute: prepend a different byte
        n += 1
        m = h
        P2, Q2 = (P, Q) if m % 5 == 0 else ((Q, P) if m % 5 == 4 else (P, P))
        if (o, e) != (P2, Q2):
            bad += 1
print("selector checks", n, "mismatch", bad)


def val(w):
    return tuple(run(w, j, w[0]) for j in range(5))


for k in (2, 3, 4):
    for t in (1, 5, 6):
        fam = []
        for xs in itertools.product((1, 2), repeat=k):
            for Z in ((2, 2, 2, 2), (2, 3, 2, 3)):
                fam.append((1, 2, 3) + sum(((x, 3) for x in xs), ()) + Z + (1,) * t)
        fam.sort()
        v = [val(w) for w in fam]
        G = 1 + sum(v[i] != v[i + 1] for i in range(len(v) - 1))
        print(k, t, "Q", len(set(v)), "G", G, "2^(k+1)", 2 ** (k + 1))
# acyclicity test, Boolean OR over a<b
S = [False, True]
h = {"a": False, "b": True}
E = set()
for p in S:
    for s in S:
        if p != (p or s):
            E.add((p, p or s))
    for s in S:
        for t in S:
            x = p or h["a"] or s
            y = p or h["b"] or t
            if x != y:
                E.add((x, y))
print("OR edges", E)
