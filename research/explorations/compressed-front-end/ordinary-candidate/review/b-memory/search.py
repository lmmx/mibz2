"""search.py WORKERS SEED SECONDS OUT [MAXMS] [JIT]: layouts that go on towards the larger ratio, judged by the least of several runs with jitter"""
import random, sys, time, json, model
from t1 import layout
w, seed, secs, o = int(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3]), sys.argv[4]
most = float(sys.argv[5]) if len(sys.argv) > 5 else 250.0; jit = float(sys.argv[6]) if len(sys.argv) > 6 else 0.05
g = random.Random(seed)
def norm(v):
    r = []
    for b in v:
        b = list(b)
        if b[0] == "s": b[1] = round(min(max(b[1], 0.0), 60.0), 1)
        elif b[0] in "bl": b[1] = min(max(int(b[1]), 300), 899_980); b[2] = round(min(max(b[2], 0), 60), 1) if b[2] > 0.4 else 0
        r.append(tuple(b))
    return r
def score(v, k=4):
    ms = sum(b[1] if b[0] == "s" else b[2] if b[0] in "bl" else 0 for b in v)
    r = model.ratio(v, w, tuple(range(1, k + 1)), jit)
    return min(x[0] for x in r) * 0.7 + 0.3 * sum(x[0] for x in r) / k - max(0, ms - most) * 0.004
def rnd():
    c = g.random()
    if c < .45: return ("s", g.uniform(0, 25))
    if c < .6: return ("b", g.choice([g.randint(1000, 899_980), g.randint(655_000, 899_980)]), 0 if g.random() < .7 else g.uniform(0, 25))
    if c < .7: return ("c", g.randint(1, 9))
    return ("l", g.choice([655_370, g.randint(655_370, 899_980), g.randint(655_370, 899_980), g.randint(1000, 899_980)]), 0 if g.random() < .8 else g.uniform(0, 25))
def mutate(v):
    v = list(v)
    for _ in range(g.choice([1, 1, 1, 2, 3])):
        i = g.randrange(len(v)); c = g.random()
        if c < .08: v[i] = rnd()
        elif c < .16: v.insert(i, rnd())
        elif c < .24 and len(v) > 3: v.pop(i)
        elif c < .32: j = g.randrange(len(v)); v[i], v[j] = v[j], v[i]
        elif c < .38: j = min(max(i + g.choice([-1, 1]), 0), len(v) - 1); v[i], v[j] = v[j], v[i]
        elif c < .42: v.insert(i, v[g.randrange(len(v))])
        else:
            b = v[i]
            if b[0] == "s": v[i] = ("s", b[1] + g.gauss(0, g.choice([.5, 2, 6])))
            elif b[0] == "c": v[i] = ("c", g.randint(1, 9))
            elif g.random() < .7: v[i] = (b[0], b[1] + g.choice([g.gauss(0, 30), g.gauss(0, 3000), g.gauss(0, 60000)]), b[2])
            else: v[i] = (b[0], b[1], max(0, b[2] + g.gauss(0, 4)))
    return norm(v)
start = [("s", 1.0), ("l", 655_370, 0)]
pop = []
for st, L in (("7 r 8 r r", 8), ("r 7 r r r 8 r r r", 6), ("r r r", 8), ("7 r r 8 r", 6), ("7 r r r r r r", 6)):
    for _ in range(2):
        try: v = norm(layout(w, L, 655_370, st.split(), OFF=g.uniform(1, 3), GAP=g.uniform(.5, 1.5)))
        except AssertionError: continue
        pop.append((score(v), v))
if len(sys.argv) > 7: pop = [(score(v), v) for v in [norm(json.load(open(f))) for f in sys.argv[7:]]]
t0 = time.time(); n = 0; pop.sort(key=lambda x: -x[0]); T = .02
while time.time() - t0 < secs:
    n += 1; T = .02 * (1 - (time.time() - t0) / secs) + 1e-4
    i = min(int(g.expovariate(.4)), len(pop) - 1); v = mutate(pop[i][1]); s = score(v)
    if s > pop[i][0] - T * g.random() ** 3 * (i > 0): pop[i] = (s, v); pop.sort(key=lambda x: -x[0])
    if n % 3000 == 0: pop[-1] = pop[0]; pop = pop[:10]
s, v = pop[0]
json.dump(v, open(o, "w"))
print(f"{w} workers, seed {seed}: {n} layouts, {s:+.3f}, runs {[f'{x[0]:+.3f} {x[1]} {x[2]}' for x in model.ratio(v, w, (11, 12, 13), jit)]}, {len(v)} blocks, {sum(b[1] if b[0] == 's' else b[2] if b[0] in 'bl' else 0 for b in v):.0f} ms"); print(v)
