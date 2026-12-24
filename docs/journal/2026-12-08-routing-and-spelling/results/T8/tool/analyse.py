import json, sys, statistics as st
from collections import Counter, defaultdict

rows = [json.loads(l) for l in open(sys.argv[1])]


def rel(v, a):
    l0, lr = a["l0"], a["lr"]
    lam = v[lr] if l0 != lr else 0
    return [x - lam * t for x, t in zip(v, a["dt"])]


def nz(v):
    return any(v)


out = {}
N = len(rows)
obs = [a for a in rows if a["rel_l1"]]
print(
    f"blocks {N}; peripheral obstruction (dw not in span dt) {len(obs)}; dt==0 (l0==lr) {sum(a['l0'] == a['lr'] for a in rows)}"
)
# symbol census
symb = Counter()
mixed = Counter()
blocks_with = Counter()
for a in rows:
    for c, v in a["symbols"].items():
        c = int(c)
        symb[c] += v["count_rows"]
        blocks_with[c] += 1
        if v["literal_runs"]:
            mixed[c] += 1
print("count values: rows / blocks / blocks where letter also literal")
for c in sorted(symb):
    print(f"  {c:3d} rows={symb[c]:6d} blocks={blocks_with[c]:3d} mixed_blocks={mixed[c]}")


# byte-10 association
def has10(a):
    return "10" in a["symbols"]


def has10w(a):
    return "10" in a["symbols"] and nz(a["symbols"]["10"]["d_countruns"])


tab = Counter((has10(a), bool(a["rel_l1"])) for a in rows)
print("has byte-10 count x obstructed:", dict(tab))
tab = Counter((has10w(a), bool(a["rel_l1"])) for a in rows)
print("byte-10 count runs with nonzero boundary x obstructed:", dict(tab))


# counterfactuals
def part(a, pred):
    K = a["kappa"]
    s = [0] * K
    for c, v in a["symbols"].items():
        if pred(int(c), v):
            for k in range(K):
                s[k] += (int(c) - 1) * v["d_countruns"][k]
    return s


cf = Counter()
for a in rows:
    no10 = nz(rel(part(a, lambda c, v: c != 10), a))
    only10 = nz(rel(part(a, lambda c, v: c == 10), a))
    pure = nz(rel(part(a, lambda c, v: v["literal_runs"] == 0), a))
    mix = nz(rel(part(a, lambda c, v: v["literal_runs"] > 0), a))
    cf[(bool(a["rel_l1"]), no10, only10)] += 1
    a["_pure"], a["_mix"], a["_no10"], a["_only10"] = pure, mix, no10, only10
print("(obstructed, obstructed without byte-10 counts, byte-10 part alone obstructed):", dict(cf))
print(
    "obstructed blocks whose pure-count-letter part alone is obstructed:",
    sum(a["_pure"] for a in obs),
    "/",
    len(obs),
)
print(
    "obstructed blocks whose mixed-letter part alone is obstructed:",
    sum(a["_mix"] for a in obs),
    "/",
    len(obs),
)
print(
    "unobstructed blocks with obstructed pure part (cancellation):",
    sum(a["_pure"] for a in rows if not a["rel_l1"]),
)


# long-run structure features
def feats(a):
    ind = a["induction"]
    return dict(
        r=a["r"],
        kappa=a["kappa"],
        n_over_r=a["n"] / a["r"],
        max_run=a["max_run"],
        ge4=a["rows_in_runs_ge4"] / a["n"],
        count_rows=sum(v["count_rows"] for v in a["symbols"].values()),
        count_letters=len(a["symbols"]),
        weighted_runs=sum(v["count_runs"] for c, v in a["symbols"].items() if c != "1"),
        straddling=sum(v["straddling_count_runs"] for c, v in a["symbols"].items() if c != "1"),
        w_sum=a["w_sum"],
        steps_per_run=ind[-1]["steps"] / a["r"],
    )


def mw(x, y):
    # Mann-Whitney U as probability P(X>Y)+0.5P(=)
    s = 0
    for u in x:
        for v in y:
            s += 1 if u > v else 0.5 if u == v else 0
    return s / (len(x) * len(y))


F = [feats(a) for a in rows]
O = [bool(a["rel_l1"]) for a in rows]
print("feature: median obstructed | median unobstructed | P(obstructed > unobstructed)")
for k in F[0]:
    x = [f[k] for f, o in zip(F, O) if o]
    y = [f[k] for f, o in zip(F, O) if not o]
    print(f"  {k:16s} {st.median(x):12.4g} {st.median(y):12.4g}  {mw(x, y):.3f}")
# obstruction rate by count-letter count
by = defaultdict(lambda: [0, 0])
for f, o in zip(F, O):
    by[f["count_letters"]][0] += 1
    by[f["count_letters"]][1] += o
print("count letters present -> blocks, obstructed:", {k: tuple(v) for k, v in sorted(by.items())})
# induction: heights deviation at end
print("induction end: P^T w vs mu P^T 1")
for lab, grp in (
    ("obstructed", [a for a in rows if a["rel_l1"]]),
    ("in span", [a for a in rows if not a["rel_l1"]]),
):
    end = [a["induction"][-1] for a in grp]
    print(
        f"  {lab}: steps/r median {st.median(e['steps'] / a['r'] for e, a in zip(end, grp)):.3f}; ties/r median {st.median(e['ties'] / a['r'] for e, a in zip(end, grp)):.3f}; final total median {st.median(e['total'] for e in end)}"
    )
