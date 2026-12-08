"""T21 on synthetic exchanges: random integer IETs, BWT exchanges of random and structured texts, the spliced
Fibonacci rotors, and a hill-climb that searches for large phases / (d log2 n). Seeded; prints JSON lines."""
import json, os, sys
from math import log2
from random import Random
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from zorich import measure, lf_bands

rng = Random(20261208)
out = open(sys.argv[1], 'w') if len(sys.argv) > 1 else sys.stdout
def emit(kind, s, **kw):
    out.write(json.dumps(dict(kind=kind, **kw, **s)) + '\n'); out.flush()


def random_iet(d, n):
    cuts = set()
    while len(cuts) < d - 1:
        cuts.add(rng.randrange(1, n))
    cuts = sorted(cuts)
    lengths = [b - a for a, b in zip([0] + cuts, cuts + [n])]
    top = list(range(d)); bottom = top[:]; rng.shuffle(bottom)
    return lengths, top, bottom

# 1. random integer IETs (any permutation; reducible parts close, regular cuts are merged first)
for d in (2, 3, 4, 6, 8, 16, 32, 64, 128):
    for e in (12, 16, 20, 24, 32, 48, 64):
        for i in range(30):
            s = measure(*random_iet(d, 2 ** e))
            emit('random-iet', s, d_req=d, log2n=e, seed=i)

# 2. BWT exchanges of texts (LF of text + sentinel)
def fib(n):
    a, b = [0], [0, 1]
    while len(b) < n: a, b = b, b + a
    return b[:n]
def thue(n): return [bin(i).count('1') & 1 for i in range(n)]
def periodic_noise(n, p=37, eps=0.02):
    base = [rng.randrange(4) for _ in range(p)]
    return [rng.randrange(4) if rng.random() < eps else base[i % p] for i in range(n)]
def markov_text(n, k):
    return [rng.randrange(k) for _ in range(n)]
texts = []
for e in (10, 12, 14, 16):
    n = 2 ** e
    texts += [('fibonacci', e, fib(n)), ('thue-morse', e, thue(n)), ('periodic+noise', e, periodic_noise(n))]
    for k in (2, 4, 16, 256):
        texts += [(f'random-{k}', e, markov_text(n, k))]
for name, e, t in texts:
    s = measure(*lf_bands(t))
    emit('bwt', s, text=name, log2len=e)

# 3. spliced Fibonacci rotors (rauzy_sample_check.spliced_rotors geometry): Theta(d log n) phases
def rotors(k, a, b):
    lengths = [size for _ in range(k) for size in (b, 1, a - 1)]
    top = list(range(3 * k))
    bottom = [band for j in range(k) for band in (3 * ((j - 1) % k) + 1, 3 * j + 2, 3 * j)]
    return lengths, top, bottom
F = [1, 2]
while F[-1] < 2 ** 40: F.append(F[-1] + F[-2])
for k in (1, 2, 4, 8, 16, 64):
    for j in (10, 20, 30, 40, len(F) - 2):
        s = measure(*rotors(k, F[j], F[j + 1]))
        emit('rotors', s, k=k, a=F[j], b=F[j + 1])

# 4. hill-climb for large phases / (d log2 n), d fixed, n <= 2^e
def score(lengths, top, bottom):
    s = measure(lengths, top, bottom)
    return (s['phases'] / s['dlog'] if s['dlog'] and s['d'] >= 2 else 0.0), s
for d in (2, 3, 4, 5, 6, 8):
    for e in (10, 16, 24, 32, 48):
        best = (0.0, None, None)
        for restart in range(6):
            cur = random_iet(d, 2 ** e)
            cs, _ = score(*cur)
            for it in range(1500):
                lengths, top, bottom = list(cur[0]), cur[1], list(cur[2])
                r = rng.random()
                if r < 0.15:
                    i, j = rng.sample(range(d), 2); bottom[i], bottom[j] = bottom[j], bottom[i]
                else:
                    i = rng.randrange(d)
                    scale = 2 ** rng.randrange(0, max(1, e - 2))
                    lengths[i] = max(1, lengths[i] + rng.choice((-1, 1)) * rng.randrange(1, scale + 1))
                    if sum(lengths) > 2 ** e: continue
                ns, _ = score(lengths, top, bottom)
                if ns >= cs:
                    cur, cs = (lengths, top, bottom), ns
            if cs > best[0]:
                best = (cs, cur, score(*cur)[1])
        cs, cur, s = best
        emit('hill-climb', s, d_req=d, log2n_max=e, lengths=cur[0], bottom=cur[2])
