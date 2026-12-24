"""Check ChatGPT's 16:12Z phase bound  #phases + #ties <= 2d + sum_i log2(lambda_i)  on LF exchanges of texts."""

import math, json
from itertools import groupby
from random import Random
from rauzy_sample_check import induce, psi_bands


def exchange(text):
    text = tuple(text) + (-1,)
    n = len(text)
    rot = [text[p:] + text[:p] for p in range(n)]
    sa = sorted(range(n), key=rot.__getitem__)
    bwt = [text[(p - 1) % n] for p in sa]
    recs = []
    pos = 0
    for c, g in groupby(bwt):
        w = sum(1 for _ in g)
        recs.append((c, pos, w))
        pos += w
    return recs


rng = Random(5)
worst = 0
cases = 0
texts = []
for _ in range(300):
    k = rng.choice((2, 3, 4, 8))
    n = rng.randrange(5, 400)
    texts.append([rng.randrange(k) for _ in range(n)])
    texts.append(
        [x for _ in range(rng.randrange(1, 30)) for x in [rng.randrange(k)] * rng.randrange(1, 12)]
    )
a, b = [0], [0, 1]
while len(b) < 3000:
    a, b = b, b + a
texts.append(b[:2584])
texts.append(b[:1597])
t = json.dumps([{"id": "Q" + str(i), "v": i % 7} for i in range(120)], separators=(",", ":"))
texts.append([ord(c) for c in t])
for text in texts:
    recs = exchange(text)
    lengths, top, bottom, words = psi_bands(recs, {})
    d = len(lengths)
    if d < 2:
        continue
    _, (phases, ties, rot) = induce(lengths, top, bottom, words)
    bound = 2 * d + sum(math.log2(l) for l in lengths)
    worst = max(worst, (phases + ties) / bound)
    cases += 1
    assert phases + ties <= bound, (phases, ties, bound)
print(f"{cases} exchanges: phases+ties <= 2d + sum log2 lambda in all; worst ratio {worst:.3f}")
