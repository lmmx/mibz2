"""three streams: 450,010 rows and 899,000 of a text's kind, then a page of a dump's lines repeated so that the block is a whole number of periods"""
import bz2, random, sys
rng = random.Random(5)
words = ["".join(rng.choice("etaoinshrdlucmf") for _ in range(rng.randint(2, 9))) for _ in range(3000)]
def text(n):
    o = []; s = 0
    while s < n: w = rng.choice(words) + " "; o.append(w); s += len(w)
    return "".join(o).encode()[:n]
def pages(n):
    o = []; s = 0; i = rng.randrange(1000)
    while s < n:
        i += 7919; w = f"  <page>\n    <ns>0</ns>\n    <id>{i % 999983}</id>\n  </page>\n"; o.append(w); s += len(w)
    return "".join(o).encode()[:n]
from collections import Counter
for P, k in ((99_990, 9), (29_997, 30), (299_970, 3), (149_985, 6)):
    p = pages(P); d = p * k
    f = bz2.compress(text(450_010)) + bz2.compress(text(899_000)) + bz2.compress(d); open(f"w/per-{P}.bz2", "wb").write(f); print(P, len(d), len(f))
