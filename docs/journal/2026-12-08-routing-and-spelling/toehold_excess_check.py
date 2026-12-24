"""15:26Z checks against weighted_toehold_check.py: the weighted excess (weighted samples minus ordinary samples)
in periodic families u^{2k} grows with k exactly when u acts on the two RLE1 tracks as the swap; a single run
a^n d (the C5) gives excess about 2n/5 with r = 2; an aperiodic two-state transducer can also give linear excess."""

from weighted_toehold_check import check, cyclic_sa


def predict(ms):
    if any(m % 5 in (1, 2, 3) for m in ms):
        return "copy"
    return "swap" if sum(m % 5 == 4 for m in ms) % 2 else "id"


letters = (2, 3, 4, 6, 7)
rows = []
for ms in [
    (4, 4, 4),
    (4, 4, 5),
    (4, 5, 5),
    (5, 5, 5),
    (4, 4, 2),
    (9, 4, 4),
    (4, 4, 4, 4),
    (4, 4, 4, 4, 4),
    (4, 9, 10),
    (4, 4, 10, 5),
    (14, 4, 5),
]:
    ex = []
    for k in (2, 4, 8, 16):
        u = sum(((letters[i],) * m for i, m in enumerate(ms)), ())
        s = check(u * (2 * k) + (5,), False, False)
        ex.append((s["weighted_samples"] - s["samples"], s["r"], s["weight_exceptions"]))
    grows = ex[-1][0] > ex[-2][0] > ex[-3][0]
    rows.append(
        (
            ms,
            predict(ms),
            "grows" if grows else "bounded",
            [e[0] for e in ex],
            [e[1] for e in ex],
            [e[2] for e in ex],
        )
    )
for r in rows:
    print(r)
print("prediction matches:", all((p == "swap") == (g == "grows") for _, p, g, *_ in rows))
for n in (20, 40, 80, 160, 320):
    s = check((2,) * n + (5,), False, False)
    print(
        "a^n d: n",
        n,
        "r",
        s["r"],
        "excess",
        s["weighted_samples"] - s["samples"],
        "zeta",
        s["weight_exceptions"],
    )

from itertools import groupby


def excess(t, weight):
    n = len(t)
    sa = cyclic_sa(t)
    L = [t[(p - 1) % n] for p in sa]
    e = []
    seen = 0
    for c in t:
        e.append(weight(seen, c))
        seen |= c == 1
    lab = [(L[x], e[(sa[x] - 1) % n]) for x in range(n)]
    runs = lambda s: sum(1 for _ in groupby(s))
    return runs(L), runs(lab) - runs(L), sum(w != 1 for w in e)


for k in (8, 16, 32, 64, 128, 256):
    t = (0,) * k + (1,) + (0,) * k + (2,)
    print("k", k, "(r, excess, zeta)", excess(t, lambda s, c: 2 if s and c == 0 else 1))
