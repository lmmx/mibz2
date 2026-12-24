"""20:52Z: periods p <= P of a concatenation V = AB are exactly those that are periods of A, of B and of the seam word
S = suf_P(A) pre_P(B) (period bit: X[i] = X[i+p] wherever both positions exist)."""

import random


def mask(X, P):
    return {p for p in range(1, P + 1) if all(X[i] == X[i + p] for i in range(len(X) - p))}


rng = random.Random(6)
bad = n = 0
for _ in range(60000):
    P = rng.randint(1, 6)
    A = "".join(rng.choice("abc"[: rng.randint(1, 3)]) for _ in range(rng.randint(1, 14)))
    B = "".join(rng.choice("abc"[: rng.randint(1, 3)]) for _ in range(rng.randint(1, 14)))
    S = A[-P:] + B[:P]
    n += 1
    bad += mask(A + B, P) != (mask(A, P) & mask(B, P) & mask(S, P))
print(f"{n} word/split cases (P = 1..6): M_AB = M_A & M_B & M_S violated {bad} times")
