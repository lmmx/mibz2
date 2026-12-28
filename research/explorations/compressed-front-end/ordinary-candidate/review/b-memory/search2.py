"""search2.py WORKERS SEED SECONDS OUT JIT START..: flows (one wait, then list blocks) that go on towards the larger ratio, judged by many runs with noise"""
import random, sys, time, json, model
w, seed, secs, o, jit = int(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3]), sys.argv[4], float(sys.argv[5])
g = random.Random(seed)
def score(x, seeds=range(1, 6)):
    r = model.ratio(x["blocks"], w, seeds, jit); a = sorted(t[1] for t in r); b = sorted(t[2] for t in r)
    med = b[len(b) // 2] / a[len(a) // 2] - 1; top = b[-1] / a[-1] - 1
    pads = sum(b[1] if b[0] == "s" else 0 for b in x["blocks"][1:])
    return min(med, top + .05) * .7 + .3 * top - pads * 0.0004
def clamp(b):
    b = list(b)
    if b[0] in "bl": b[1] = min(max(int(b[1]), 300), 899_980); b[2] = b[2] if b[2] > 1 else 0
    if b[0] == "s": b[1] = round(min(max(b[1], 0), 40), 1)
    return tuple(b)
def mutate(x):
    v = list(map(tuple, x["blocks"])); k = x["setup"]
    for _ in range(g.choice([1, 1, 2, 3, 4])):
        i = g.randrange(1, len(v)); c = g.random()
        if c < .1 and len(v) > k + 2: v.pop(i); k -= i < k
        elif c < .2: v.insert(i, g.choice([v[g.randrange(1, len(v))], ("l", g.randint(655_370, 899_980), 0), ("s", g.uniform(0, 12)), ("c", g.randint(1, 9)), ("b", g.randint(300, 899_980), 0)])); k += i < k
        elif c < .3: j = g.randrange(1, len(v)); v[i], v[j] = v[j], v[i]
        elif c < .4: j = min(max(i + g.choice([-1, 1]), 1), len(v) - 1); v[i], v[j] = v[j], v[i]
        elif c < .5 and v[0][1] > 700_000: v[0] = ("b", v[0][1] + g.gauss(0, 20000), v[0][2])
        elif v[i][0] == "s": v[i] = ("s", v[i][1] + g.gauss(0, 3))
        elif v[i][0] == "c": v[i] = ("c", g.randint(1, 9))
        else:
            d = g.choice([g.gauss(0, 100), g.gauss(0, 4000), g.gauss(0, 60000)]); t = v[i][1]
            for j in range(1, len(v)):
                if v[j][0] == v[i][0] and (j == i or abs(v[j][1] - t) < 2000 and g.random() < .5): v[j] = (v[j][0], v[j][1] + d, v[j][2])
    return {"setup": k, "blocks": [clamp(b) for b in v]}
pop = [(score(s), s) for s in (json.load(open(f)) for f in sys.argv[6:])]; pop = (pop * 8)[:8]; first = pop[0][0]
t0 = time.time(); n = 0
while time.time() - t0 < secs:
    n += 1; T = .02 * (1 - (time.time() - t0) / secs); i = min(int(g.expovariate(.5)), len(pop) - 1); y = mutate(pop[i][1])
    if len(y["blocks"]) < 4 or y["setup"] < 1 or len(y["blocks"]) > 9 * w: continue
    s = score(y)
    if s > pop[i][0] - T * g.random() ** 3 * (i > 0): pop[i] = (s, y); pop.sort(key=lambda x: -x[0])
    if n % 400 == 0: pop[-1] = pop[0]
s, y = pop[0]; json.dump(y, open(o, "w"))
r = model.ratio(y["blocks"], w, range(50, 81), jit); a = sorted(t[1] for t in r); b = sorted(t[2] for t in r)
print(f"{w} workers seed {seed}: {n} layouts, {first:+.3f} to {s:+.3f}; 31 other seeds: median {a[15]} {b[15]} {b[15] / a[15] - 1:+.3f} highest {a[-1]} {b[-1]} {b[-1] / a[-1] - 1:+.3f}; setup {y['setup']} of {len(y['blocks'])}"); print(y["blocks"])
