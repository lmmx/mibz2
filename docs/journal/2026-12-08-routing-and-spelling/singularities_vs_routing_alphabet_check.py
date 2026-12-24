"""16:52Z: for every irreducible, reduced discrete interval exchange (bottom word beta in top indices, no beta-adjacent
top neighbours), the number of singularities kappa (cycles of Veech's tau) is at most des(beta), the number of
descents of the bottom word; 1 + des(beta) is the minimal routing alphabet (stable-partition realisation).
For a BWT, des(beta) <= q - 1, which is ChatGPT's 16:52Z bound. Exhaustive for d <= 8."""

import itertools


def kappa(bottom):
    d = len(bottom)
    pi = [0] * (d + 1)
    for pos, i in enumerate(bottom):
        pi[i + 1] = pos + 1
    inv = [0] * (d + 2)
    for j in range(1, d + 1):
        inv[pi[j]] = j

    def tau(j):
        if j == 0:
            return inv[1] - 1
        if j == inv[d]:
            return d
        return inv[pi[j] + 1] - 1

    seen = [False] * (d + 1)
    k = 0
    for j in range(d + 1):
        if not seen[j]:
            k += 1
            x = j
            while not seen[x]:
                seen[x] = True
                x = tau(x)
    return k


des = lambda b: sum(1 for x, y in zip(b, b[1:]) if y < x)


def irreducible(b):
    d = len(b)
    pos = [0] * d
    for p, i in enumerate(b):
        pos[i] = p
    return all(set(pos[:k]) != set(range(k)) for k in range(1, d))


def reduced(b):
    pos = {i: p for p, i in enumerate(b)}
    return all(pos[i + 1] != pos[i] + 1 for i in range(len(b) - 1))


tested = tight = 0
for d in range(2, 9):
    for b in itertools.permutations(range(d)):
        if irreducible(b) and reduced(b):
            k, D = kappa(list(b)), des(b)
            assert k <= D, (b, k, D)
            tested += 1
            tight += k == D
print(
    "irreducible reduced permutations, d = 2..8:",
    tested,
    "; kappa <= des(beta) in all; equality in",
    tight,
)
