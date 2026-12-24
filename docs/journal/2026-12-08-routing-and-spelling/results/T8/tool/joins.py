import json, sys, random
from collections import Counter

rows = [json.loads(l) for l in open(sys.argv[1])]


def in_span(v, a):
    l0, lr = a["l0"], a["lr"]
    lam = v[lr] if l0 != lr else 0
    return not any(x - lam * t for x, t in zip(v, a["dt"]))


def size(a):  # cut vertices per class: interior marks = order+1, plus domain ends
    s = [o + 1 for o in a["orders"]]
    s[a["l0"]] -= 0
    return s


pos = Counter()
rng = random.Random(20261208)
exp = 0.0
T = 400
gt_sizes = []
for a in rows:
    K = a["kappa"]
    lj = {c: (s, e) for c, s, e in a["letter_joins"]}
    occ = [c for c, _, _ in a["letter_joins"]]
    e0 = lj[0][1]
    pos[
        "E0 in first class"
        if e0 == a["l0"]
        else "E0 in last class"
        if e0 == a["lr"]
        else "E0 elsewhere"
    ] += 1
    # null: redraw the classes of every join touching a count letter, keep l0, lr; count obstructions
    sz = [o + 1 for o in a["orders"]]
    tot = sum(sz)
    cl = list(range(K))
    sym = a["symbols"]
    hit = 0
    for _ in range(T):
        draw = {}
        dw = [0] * K
        for c, v in sym.items():
            c = int(c)
            s, e = lj[c]
            s2 = (
                a["l0"]
                if s == a["l0"] and occ.index(c) == 0
                else draw.setdefault(("j", occ.index(c)), rng.choices(cl, sz)[0])
            )
            e2 = (
                draw.setdefault(("j", occ.index(c) + 1), rng.choices(cl, sz)[0])
                if occ.index(c) + 1 < len(occ)
                else a["lr"]
            )
            if v["literal_runs"]:
                continue  # mixed letter (10): keep observed count-run boundary
            dw[e2] += c - 1
            dw[s2] -= c - 1
        if "10" in sym:
            for k in range(K):
                dw[k] += 9 * sym["10"]["d_countruns"][k]
        hit += not in_span(dw, a)
    exp += hit / T
    gt_sizes.append(max(sz) / tot)
print(dict(pos))
print(f"observed obstructed 103; null (join classes redrawn by class size) expected {exp:.1f}")
import statistics as st

print("largest class share of cut vertices: median", round(st.median(gt_sizes), 3))
