"""Tables for RESULTS.md from data/*.jsonl (standard library only). Run from the repository root:
python3 research/synthesis/free-closure-carry-depth/summary.py"""
import json, math, os, statistics as st

D = os.path.join(os.path.dirname(os.path.abspath(__file__)), "data")


def load(name):
    with open(os.path.join(D, name)) as f:
        return [json.loads(line) for line in f]


def quant(xs, ps=(0, 0.1, 0.5, 0.9, 1)):
    s = sorted(xs)
    return [s[int(p * (len(s) - 1))] for p in ps]


def corr(x, y):
    mx, my = st.mean(x), st.mean(y)
    sx = math.sqrt(sum((a - mx) ** 2 for a in x))
    sy = math.sqrt(sum((b - my) ** 2 for b in y))
    return sum((a - mx) * (b - my) for a, b in zip(x, y)) / (sx * sy)


def slope(x, y):
    mx, my = st.mean(x), st.mean(y)
    return sum((a - mx) * (b - my) for a, b in zip(x, y)) / sum((a - mx) ** 2 for a in x)


if __name__ == "__main__":
    R = load("wikidata.jsonl")
    tot = sum(o["free_steps"] for o in R)
    print(f"Wikidata: {len(R)} blocks, n {sum(o['n'] for o in R):,}, r {sum(o['r'] for o in R):,}, "
          f"free steps {tot:,} ({sum(o['ties'] for o in R):,} ties, {sum(o['strict'] for o in R):,} strict), "
          f"re-tests per free step {sum(o['retests'] for o in R) / tot:.2f}")
    print("quantiles (min, p10, median, p90, max) per block:")
    for k in ("n", "r", "q", "rho", "rounds", "carry", "zdepth", "wdepth", "round50", "round90", "round99"):
        print(f"  {k:8s} {quant([o[k] for o in R])}")
    print(f"  n/r      {[round(v, 1) for v in quant([o['n'] / o['r'] for o in R])]}")
    print(f"  rounds - carry {quant([o['rounds'] - o['carry'] for o in R])}")
    cum, acc = [], 0
    for i in range(12):
        acc = sum(sum(o["per_round"][: i + 1]) for o in R)
        cum.append(round(acc / tot, 4))
    print("pooled share of free steps done by round 1..12:", cum)
    print("correlation with per-block measures:")
    feats = [("rho", lambda o: o["rho"]), ("log n", lambda o: math.log(o["n"])), ("n/r", lambda o: o["n"] / o["r"]),
             ("log r", lambda o: math.log(o["r"])), ("carry", lambda o: o["carry"])]
    for t in ("rounds", "carry", "wdepth", "round99"):
        Y = [o[t] for o in R]
        print(f"  {t:8s}", {nm: round(corr([f(o) for o in R], Y), 2) for nm, f in feats})
    print(f"  rho ~ log r {corr([o['rho'] for o in R], [math.log(o['r']) for o in R]):.2f}")
    one = sum(len({m[1] for m in o["longest"]}) == 1 for o in R)
    narrow = sum(all(m[4] <= 3 for m in o["longest"]) for o in R)
    print(f"longest carry: one slid band in {one}/{len(R)} blocks; every partner of width <= 3 in {narrow}")
    for o in sorted(R, key=lambda o: -o["carry"])[:3]:
        L = o["longest"]
        print(f"  block {o['block']}: carry {o['carry']}, rounds {o['rounds']}, band width {L[0][3]} -> {L[-1][3]}, "
              f"partners {len({m[2] for m in L})} distinct, widths {sorted({m[4] for m in L})}, rounds {L[0][5] + 1}..{L[-1][5] + 1}")
    B = load("wikidata_desc.jsonl")
    print("descending draw order against ascending:")
    for k in ("free_steps", "rounds", "carry", "zdepth", "wdepth"):
        print(f"  {k:10s} equal on {sum(a[k] == b[k] for a, b in zip(R, B))}/{len(R)}, median {st.median(a[k] for a in R)} / "
              f"{st.median(b[k] for b in B)}, max {max(a[k] for a in R)} / {max(b[k] for b in B)}, "
              f"max |diff| {max(abs(a[k] - b[k]) for a, b in zip(R, B))}")
    print("block-size sweep (the first 36,000,000 decoded bytes, bzip2 -1 .. -9; last, short block dropped):")
    rows = []
    for L in (1, 2, 3, 5, 7, 9):
        S = load(f"sweep_level{L}.jsonl")[:-1]
        md = lambda k: st.median(o[k] for o in S)
        mx = lambda k: max(o[k] for o in S)
        rows.append((md("n"), md("rounds"), md("carry"), md("zdepth"), md("wdepth")))
        print(f"  -{L}: {len(S):3d} blocks, n {md('n'):7.0f}, r {md('r'):6.0f}, n/r {st.median(o['n'] / o['r'] for o in S):4.1f}, "
              f"rho {md('rho'):4.1f}, log2 n {math.log2(md('n')):4.1f} | rounds {md('rounds'):5.1f} (max {mx('rounds')}) | "
              f"carry {md('carry'):5.1f} (max {mx('carry')}) | zdepth {md('zdepth'):4.1f} | wdepth {md('wdepth'):4.1f} "
              f"(max {mx('wdepth')}) | round99 {md('round99')}")
    for i, name in ((1, "rounds"), (2, "carry"), (3, "zdepth"), (4, "wdepth")):
        x = [math.log(r[0]) for r in rows]
        print(f"  median {name}: exponent in n {slope(x, [math.log(r[i]) for r in rows]):.2f}, "
              f"per doubling of n {slope([math.log2(r[0]) for r in rows], [r[i] for r in rows]):.2f}")
