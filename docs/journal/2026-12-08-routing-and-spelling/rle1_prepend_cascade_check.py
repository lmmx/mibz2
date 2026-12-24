"""RLE1 under prepending is a cascade: the update of the tail/counter payload depends on the
history only through its right-stable head (b, m mod 5).  The value's fragmentation lives in the
passive coordinate; the geometry a collective evaluator needs is that of the head."""

from collections import defaultdict
from itertools import product, groupby
from random import Random
from rle1_floor_convexity import normal, full


def head(w):
    b = w[0]
    m = next((j for j, x in enumerate(w) if x != b), len(w))
    return None if m == len(w) else (b, m % 5)


def rest(w):
    n = normal(w)
    return n[3:]  # (A, B, N, D)


rng = Random(7)
A = (0, 1, 2, 3, 254, 255)
act = defaultdict(dict)
kinds = defaultdict(set)
dN = defaultdict(set)
dD = defaultdict(set)
sw = defaultdict(set)
n = 0
for _ in range(60000):
    h = tuple(rng.choice(A) if rng.random() < 0.6 else 1 for _ in range(rng.randrange(2, 13)))
    if head(h) is None:
        continue
    c = rng.choice(A)
    key = (c, head(h))
    r0, r1 = rest(h), rest((c,) + h)
    assert act[key].setdefault(r0, r1) == r1, (
        key,
        r0,
        r1,
    )  # a function of the payload, per (letter, head)
    (A0, B0, N0, D0), (A1, B1, N1, D1) = r0, r1
    if A0 != B0:
        kinds[key].add(
            "keep"
            if (A1, B1) == (A0, B0)
            else "swap"
            if (A1, B1) == (B0, A0)
            else "copyA"
            if A1 == B1 == A0
            else "copyB"
            if A1 == B1 == B0
            else "other"
        )
    dN[key].add(N1 - N0)
    dD[key].add((D1 - D0) if not (A0 != B0 and (A1, B1) == (B0, A0)) else None)
    if A0 != B0 and (A1, B1) == (B0, A0):
        sw[key].add(D1 + D0)
    n += 1
print("transitions", n, "keys", len(act))
print(
    "selector action per (letter, head) is a single T2 element:",
    all(len(v) == 1 for v in kinds.values()),
    sorted({k for v in kinds.values() for k in v}),
)
print("N increment constant per (letter, head):", all(len(v) == 1 for v in dN.values()))
bad = [(k, v) for k, v in dD.items() if len(v - {None}) > 1]
print("D increment constant per (letter, head) when not swapping:", not bad, bad[:3])
print("D' = -D + const per (letter, head) when swapping:", all(len(v) == 1 for v in sw.values()))
# where the floor fragmentation lives: complete floors over {0,1,2}, depth 6
ws = sorted(product((0, 1, 2), repeat=6))


def runs(ks):
    return sum(1 for _ in groupby(ks))


vals = [full(w) for w in ws]
heads = [head(w) or ("run", w[0]) for w in ws]
tail = [normal(w)[3:5] if head(w) else None for w in ws]
print(
    "floor 3^6:",
    len(ws),
    "words | runs of E",
    runs(vals),
    "| runs of head",
    runs(heads),
    "| runs of tail exits",
    runs(tail),
)

# affine form of the counter action per (letter, head)
from collections import defaultdict as _dd

rng = Random(11)
A = (0, 1, 2, 3, 4, 250, 254, 255)
samples = _dd(list)
for _ in range(80000):
    h = tuple(
        rng.choice(A) if rng.random() < 0.55 else rng.choice((1, 4))
        for _ in range(rng.randrange(2, 14))
    )
    if head(h) is None:
        continue
    c = rng.choice(A + (1, 1, 4, 4))
    samples[(c, head(h))].append((rest(h), rest((c,) + h)))
ok = True
forms = set()
for key, S in samples.items():
    found = None
    for a in (-1, 0, 1):
        for b in (-1, 0, 1):
            ts = {(N1 - N0 - a * D0, D1 - b * D0) for (A0, B0, N0, D0), (A1, B1, N1, D1) in S}
            if len(ts) == 1:
                found = (a, b)
                break
        if found:
            break
    if not found:
        ok = False
        print("no affine fit", key, S[:3])
        break
    forms.add(found)
print(
    "keys",
    len(samples),
    "| (N,D) -> (N + a*D + t, b*D + s) with one (a,b,t,s) per (letter, head):",
    ok,
    "| (a,b) forms",
    sorted(forms),
)
