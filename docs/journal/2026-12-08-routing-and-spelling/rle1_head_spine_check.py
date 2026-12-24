"""Right-stable head coordinate of RLE1: geometric cost is the spine, not convexity."""

from itertools import product, groupby
from random import Random
from rle1_floor_convexity import run, full, normal


def head(w):
    b = w[0]
    m = next((j for j, x in enumerate(w) if x != b), len(w))
    return ("run", b, len(w) % 5) if m == len(w) else ("head", b, m % 5)


def runs(keys):
    return sum(1 for _ in groupby(keys))


# 1. complete floors: per bucket G = 2d-1 for interior letters, d for the extremes
for A, ds in [
    ((0, 1, 2), range(3, 10)),
    ((0, 1, 2, 3), range(3, 9)),
    ((0, 1, 254, 255), range(3, 8)),
]:
    for d in ds:
        ws = sorted(product(A, repeat=d))
        for i, b in enumerate(A):
            g = runs([head(w) for w in ws if w[0] == b])
            assert g == (d if i in (0, len(A) - 1) else 2 * d - 1), (A, d, b, g)
print("complete floors: head runs per bucket = 2d-1 (interior), d (extreme letters)")
# 2. right-stability: head(ws)=head(w) whenever w contains a break
rng = Random(1)
for _ in range(20000):
    w = tuple(rng.choice((0, 1, 2, 255)) for _ in range(rng.randrange(2, 12)))
    s = tuple(rng.choice((0, 1, 2, 255)) for _ in range(rng.randrange(0, 6)))
    if head(w)[0] == "head":
        assert head(w + s) == head(w)
print("right-stability of the head on broken words: 20,000 random checks")
# 3. selected families: per bucket, runs <= 2M-1 where M = distinct head classes present... measured
worst = 0
for _ in range(2000):
    fam = sorted(
        {
            tuple(rng.choice((0, 1, 2, 3)) if rng.random() < 0.5 else 1 for _ in range(10))
            for _ in range(rng.randrange(5, 400))
        }
    )
    for b in (0, 1, 2, 3):
        ks = [head(w) for w in fam if w[0] == b]
        if not ks:
            continue
        M = len(
            {
                w.index(next(x for x in w if x != b)) if any(x != b for x in w) else -1
                for w in fam
                if w[0] == b
            }
        )
        assert runs(ks) <= 2 * M - 1
        worst = max(worst, runs(ks) / (2 * M - 1))
print(
    "selected families: runs per bucket <= 2M-1 (M = distinct head-run lengths present); max ratio",
    round(worst, 3),
)
# 4. the five witnesses occupy five consecutive spine blocks of bucket 1, so four cuts separate them
W = ["11111001", "10222121", "11022201", "11102221", "11110221"]
ws = sorted(product((0, 1, 2), repeat=8))
keys = [head(w) for w in ws]
bi = [0]
for i in range(1, len(keys)):
    bi.append(bi[-1] + (keys[i] != keys[i - 1]))
idx = {w: i for i, w in enumerate(ws)}
pos = [bi[idx[tuple(map(int, s))]] for s in W]
print("spine block index of witnesses (m=5,1,2,3,4):", pos, "-> consecutive blocks", sorted(pos))
# 5. the stored normal form is a complete invariant of the semantic evaluation (sanity, random)
seen = {}
for _ in range(30000):
    w = tuple(rng.choice((0, 1, 2, 254, 255)) for _ in range(rng.randrange(2, 11)))
    n = normal(w)
    f = full(w)
    assert seen.setdefault(n, f) == f
print("normal form determines the full evaluation: 30,000 random words, classes", len(seen))
# 6. right-stable information can be exponentially fragmented: parity of a's before the first b, over {a<b<c}
for d in range(4, 11):
    ws = sorted(product("abc", repeat=d))
    keys = []
    for w in ws:
        s = "".join(w)
        k = s.find("b")
        keys.append(s[:k].count("a") % 2 if k >= 0 else "none")
    print(d, "parity-before-first-b runs", runs(keys))
