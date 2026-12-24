"""Summaries for T19 from t19_bands.csv (and runs.txt for rho = 1 + des(beta)).

python3 analyse.py t19_bands.csv RUNS.txt > summary.txt
"""

import csv, math, statistics as st, sys
from t19_bands import read_blocks


def rho_of(runs):
    order = sorted(range(len(runs)), key=lambda i: (runs[i][0], i))
    return 1 + sum(1 for a, b in zip(order, order[1:]) if b < a)


def q(xs, f="{:.3g}"):
    xs = sorted(xs)
    return " / ".join(f.format(x) for x in (xs[0], st.median(xs), xs[-1]))


def corr(x, y):
    mx, my = st.mean(x), st.mean(y)
    sx = math.sqrt(sum((a - mx) ** 2 for a in x))
    sy = math.sqrt(sum((b - my) ** 2 for b in y))
    return sum((a - mx) * (b - my) for a, b in zip(x, y)) / (sx * sy) if sx and sy else float("nan")


if __name__ == "__main__":
    rows = list(csv.DictReader(open(sys.argv[1])))
    rho = {}
    if len(sys.argv) > 2:
        for win, blk, n, prim, r, runs in read_blocks(sys.argv[2]):
            rho[(win, str(blk))] = rho_of(runs)
    I = lambda r, k: int(r[k])
    F = lambda r, k: float(r[k])
    print(f"blocks {len(rows)}")
    reg = [r for r in rows if I(r, "regular0")]
    print(
        f"static regular cuts: {sum(I(r, 'regular0') for r in rows)} in {len(reg)} blocks "
        + ", ".join(f"{r['window']}:{r['block']} (r {r['r']} -> d_red {r['d_red']})" for r in reg)
    )
    same = sum(
        1
        for r in rows
        if all(
            r[f"orig_{s}_{p}_{k}"] == r[f"sred_{s}_{p}_{k}"]
            for s in ("batch", "single")
            for p in ("elem", "pow")
            for k in ("R", "S", "U")
        )
    )
    print(f"sred identical to orig (R, S, U, all four schedules): {same} of {len(rows)}")
    for r in reg:
        print(
            f"  {r['window']}:{r['block']}: "
            + "; ".join(
                f"{s}: R {r[f'orig_{s}_elem_R']}->{r[f'sred_{s}_elem_R']}, S {r[f'orig_{s}_elem_S']}->{r[f'sred_{s}_elem_S']}, "
                f"U {r[f'orig_{s}_elem_U']}->{r[f'sred_{s}_elem_U']}, carry {r[f'orig_{s}_elem_carry']}->{r[f'sred_{s}_elem_carry']}"
                for s in ("batch", "single")
            )
        )
    print("\nT12 on the original exchange, min / median / max over blocks")
    for s in ("batch", "single"):
        k = lambda x: f"orig_{s}_elem_{x}"
        print(
            f"  {s:6s} R {q([I(r, k('R')) for r in rows], '{:.0f}')}; F0 {q([I(r, k('F0')) for r in rows], '{:.0f}')}; "
            f"paid rounds {q([I(r, k('P')) for r in rows], '{:.0f}')}; longest carry {q([I(r, k('carry')) for r in rows], '{:.0f}')}; "
            f"S/r {q([I(r, k('S')) / I(r, 'r') for r in rows])}; U/r {q([I(r, k('U')) / I(r, 'r') for r in rows])}"
        )
        tot = sum(I(r, k("S")) for r in rows) / sum(I(r, "r") for r in rows)
        totU = sum(I(r, k("U")) for r in rows) / sum(I(r, "r") for r in rows)
        print(
            f"         corpus S/r {tot:.4f}, U/r {totU:.4f}; floor (r2-1)/r {sum(I(r, 'r2m1') for r in rows) / sum(I(r, 'r') for r in rows):.4f}"
        )
        R = [I(r, k("R")) for r in rows]
        feats = {
            "log2 n": [math.log2(I(r, "n")) for r in rows],
            "n/r": [I(r, "n") / I(r, "r") for r in rows],
            "r": [I(r, "r") for r in rows],
            "q": [I(r, "q") for r in rows],
        }
        if rho:
            feats["rho"] = [rho[(r["window"], r["block"])] for r in rows]
        print(
            "         corr(R, x): "
            + ", ".join(f"{a} {corr(R, x):+.2f}" for a, x in feats.items())
            + f"; corr(F0, n/r) {corr([I(r, k('F0')) for r in rows], feats['n/r']):+.2f}"
            + f"; corr(carry, n/r) {corr([I(r, k('carry')) for r in rows], feats['n/r']):+.2f}"
        )
        lr = [math.log(I(r, "r")) for r in rows]
        lR = [math.log(x) for x in R]
        mx, my = st.mean(lr), st.mean(lR)
        slope = sum((a - mx) * (b - my) for a, b in zip(lr, lR)) / sum((a - mx) ** 2 for a in lr)
        print(
            f"         R/r {q([a / I(r, 'r') for a, r in zip(R, rows)])}; log-log slope of R on r {slope:.2f}"
        )
        if rho:
            print(
                f"         rho {q(feats['rho'], '{:.0f}')}; R/rho {q([a / b for a, b in zip(R, feats['rho'])])}; "
                f"R/log2 n {q([a / b for a, b in zip(R, feats['log2 n'])])}; R/(n/r) {q([a / b for a, b in zip(R, feats['n/r'])])}"
            )
        rep = sum(I(r, f"orig_{s}_pow_S") - I(r, f"orig_{s}_pow_Z") for r in rows)
        dif = sum(1 for r in rows if r[f"orig_{s}_pow_R"] != r[k("R")])
        print(
            f"         power rules on the original: {rep} repeated moves in the corpus; R changed on {dif} blocks"
        )
    print(
        "\nregular cuts of the induced exchanges along the batched schedule (sampled every 8th round)"
    )
    print(
        f"  max per block {q([I(r, 'orig_batch_regular_max') for r in rows], '{:.0f}')}; "
        f"mean per sampled round {q([F(r, 'orig_batch_regular_mean') for r in rows], '{:.1f}')}; "
        f"share of sampled rounds with one {q([I(r, 'orig_batch_regular_rounds') / max(1, I(r, 'orig_batch_regular_samples')) for r in rows])}; "
        f"max as a share of r {q([I(r, 'orig_batch_regular_max') / I(r, 'r') for r in rows])}"
    )
    dr = [r for r in rows if r["dred_batch_elem_R"]]
    print(
        f"\ndynamic re-reduction (merge regular pairs after every round), batched schedule, {len(dr)} blocks"
    )
    for p in ("elem", "pow"):
        for key in ("R", "S", "U", "P", "carry"):
            ratio = [I(r, f"dred_batch_{p}_{key}") / I(r, f"orig_batch_{p}_{key}") for r in dr]
            print(
                f"  {p} {key:5s} dred/orig {q(ratio)}; dred larger on {sum(1 for x in ratio if x > 1)} of {len(dr)}"
            )
        print(
            f"  {p} power repeats (S - Z) under re-reduction {q([I(r, f'dred_batch_{p}_S') - I(r, f'dred_batch_{p}_Z') for r in dr], '{:.0f}')}"
        )
    print(f"  merged pairs per block {q([I(r, 'dred_batch_merged') for r in dr], '{:.0f}')}")
