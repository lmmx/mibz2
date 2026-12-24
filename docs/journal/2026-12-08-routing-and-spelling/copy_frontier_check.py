"""20:28Z: exact frontier formula for first-occurrence copying with threshold L on binary straight-line programs:
K_copy(L) = sum over reachable rules with length >= L of (d(V) - 1), B_spell(L) = N - sum length(V)(d(V) - 1), where d
counts right-hand-side references from reachable rules (both slots of A -> VV) plus one for the root; checked against a
direct emitter simulation, together with K_copy <= min(N // L, G_L + 1)."""

import random, sys

sys.setrecursionlimit(100000)


def test(rng):
    t = rng.randint(2, 4)
    rules = []
    for i in range(rng.randint(3, 40)):
        syms = t + len(rules)
        rules.append((rng.randrange(syms), rng.randrange(syms)))
    root = t + len(rules) - 1
    L_ = {s: 1 for s in range(t)}
    for i, (a, b) in enumerate(rules):
        L_[t + i] = L_[a] + L_[b]
    reach = set()
    st = [root]
    while st:
        v = st.pop()
        if v in reach or v < t:
            continue
        reach.add(v)
        st += list(rules[v - t])
    d = {v: 0 for v in reach}
    d[root] += 1
    for v in reach:
        for c in rules[v - t]:
            if c in d:
                d[c] += 1
    N = L_[root]
    bad = 0
    G = 0
    for Lth in range(2, max(3, N) + 1):
        seen = set()
        K = [0]
        B = [0]

        def visit(v):
            if L_[v] < Lth:
                B[0] += L_[v]
                return
            if v in seen:
                K[0] += 1
                return
            seen.add(v)
            for c in rules[v - t]:
                visit(c)

        visit(root)
        Kf = sum(d[v] - 1 for v in reach if L_[v] >= Lth)
        Bf = N - sum(L_[v] * (d[v] - 1) for v in reach if L_[v] >= Lth)
        GL = sum(1 for v in reach if L_[v] >= Lth)
        bad += (K[0], B[0]) != (Kf, Bf) or K[0] > min(N // Lth, GL + 1)
        G += 1
    return bad, G


rng = random.Random(5)
bad = cases = 0
for _ in range(600):
    b, g = test(rng)
    bad += b
    cases += g
print(
    f"600 random binary SLPs, {cases} thresholds: violations of the exact formula or of K_copy <= min(N/L, G_L+1): {bad}"
)
