"""climb.py WORKERS SEED SECONDS NAME: flows judged by the clock itself (two programs in turn), towards the larger of least(median, highest)"""
import random, sys, time, json, subprocess, made2, re
from flow import flow
w, seed, secs, name = int(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3]), sys.argv[4]; g = random.Random(seed)
def build(p):
    C = sum(([("c", l)] * n for l, n in sorted(p["C"].items())), []); b = [("b", n, 0) for n in p["B"]]
    f = [("b", p["big"], 60 + 10 * w)] + [("b", p["big"], 0)] * (w - 1) + b + C
    f += [("l", 655_370, 0)] * p["L0"]; k = len(f)
    for q in p["G"]:
        if q[2]: f += [("s", q[2])] * q[3]
        f += [("l", q[0] + 5 * i, 0) for i in range(q[1])]
    return {"setup": min(k, 4 * w), "blocks": f}
def run(p, n):
    x = build(p); d, left, ms = made2.fill([tuple(b) for b in x["blocks"]], x["setup"]); f = f"lay/{name}.try.bz2"; open(f, "wb").write(d)
    t = subprocess.run(["./bin/tool", "clock", str(w), str(n), f], capture_output=True, text=True).stdout.splitlines()[-1]
    m = re.match(r"\s*([+-][\d.]+)%\s+([+-][\d.]+)%", t); return min(float(m[1]), float(m[2])) * .8 + .2 * float(m[1]), t.strip(), d
def mutate(p):
    p = json.loads(json.dumps(p)); p["C"] = {int(k): v for k, v in p["C"].items()}
    for _ in range(g.choice([1, 1, 2])):
        c = g.random(); G = p["G"]
        if c < .2: l = g.choice([7, 8, 9]); p["C"][l] = max(0, p["C"].get(l, 0) + g.choice([-1, 1, -w // 2, w // 2]))
        elif c < .3: p["L0"] = max(1, p["L0"] + g.choice([-1, 1]))
        elif c < .4: p["big"] = g.choice([780_000, 810_000, 840_000, 870_000, 890_000])
        elif c < .5: p["B"] = p["B"] + [g.randint(680_000, 890_000)] if g.random() < .5 else p["B"][:-1]
        elif c < .8: q = g.choice(G); q[1] = max(1, q[1] + g.choice([-2, -1, 1, 2]))
        elif c < .9: q = g.choice(G); q[2], q[3] = g.choice([(0, 0), (g.uniform(2, 15), g.randint(1, w))])
        elif len(G) > 2 and g.random() < .5: G.pop(g.randrange(len(G)))
        else: G.append([g.choice([679_000, 700_020, 722_000, 745_000, 776_000, 800_020, 826_000, 850_000, 863_700]), g.randint(1, w), 0, 0]); G.sort()
        if max(q[0] + 5 * q[1] for q in p["G"]) > p["big"] + 20_000: p["big"] = 890_000
    return p
p = {"big": 890_000, "B": [], "C": {7: w, 8: w}, "L0": w, "G": [[679_000, w, 0, 0], [776_000, w, 0, 0], [863_700, w, 0, 0]]}
n = 9 if w < 8 else 7
best = [run(p, n)[0], p]; t0 = time.time(); k = 0
while time.time() - t0 < secs:
    q = mutate(best[1])
    if sum(q["C"].values()) + len(q["B"]) + w + q["L0"] > 5 * w: continue
    k += 1; s, t, _ = run(q, n)
    if s > best[0] - 1:
        s = (s + run(q, n)[0]) / 2; r = run(best[1], n)[0]; best[0] = (best[0] + r) / 2      # both again, so that luck does not stay
        if s > best[0]: best = [s, q]; print(k, round(s, 2), t, q, flush=True)
s, t, d = run(best[1], 31); open(f"lay/{name}.bz2", "wb").write(d); json.dump(best[1], open(f"lay/{name}.json", "w")); print("31 runs", t, len(d), best[1])
