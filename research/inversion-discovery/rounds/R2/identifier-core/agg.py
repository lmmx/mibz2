"""aggregate census.py jsonl: per-rule totals, coverage of I, stitches, table sizes (usage: agg.py FILE)"""
import sys, json
import numpy as np
rows = [json.loads(l) for l in open(sys.argv[1])]
tot = lambda k: sum(r[k] for r in rows)
m, n, I, lit = tot("m"), tot("n"), tot("I"), tot("lit_visits")
print(f"blocks {len(rows)}  n {n:,}  m {m:,}  r {tot('r'):,}  thin_runs {tot('thin_runs'):,}  w1_runs {tot('w1_runs'):,}")
print(f"literal visits {lit:,} ({lit/m:.4f} m)   I = literal visits in streaks>=32: {I:,} ({I/m:.4f} m, {I/lit:.4f} of literal)")
rules = [k for k, v in rows[0].items() if isinstance(v, dict)]
print("| rule | K | K/m | cov of I | false incl (K\\I) | false/K | stretches (entries=exits) | per block | mean stretch | succ in K | K in str>=16 | K in str>=32 | non-literal K | runs with K | K x4B KiB mean/max | blocks >256KiB @4B / @3B | I steps with successor in K |")
print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
for k in rules:
    K = sum(r[k]["K"] for r in rows); cov = sum(r[k]["cov"] for r in rows); fl = sum(r[k]["false"] for r in rows)
    s = sum(r[k]["stretches"] for r in rows); nl = sum(r[k]["nonlit"] for r in rows)
    s16 = sum(r[k]["in_str16"] for r in rows); s32 = sum(r[k]["in_str32"] for r in rows)
    rk = sum(r[k]["runs_K"] for r in rows)
    kb = np.array([r[k]["K"] * 4 / 1024 for r in rows]); kb3 = np.array([r[k]["K"] * 3 / 1024 for r in rows])
    print(f"| {k} | {K:,} | {K/m:.3f} | {cov/I:.3f} | {fl:,} | {fl/K:.3f} | {s:,} | {s/len(rows):,.0f} | {K/s:.2f} | {1-s/K:.4f} | {s16/K:.3f} | {s32/K:.3f} | {nl:,} | {rk:,} | {kb.mean():.0f}/{kb.max():.0f} | {(kb>256).sum()}/{(kb3>256).sum()} | {sum(r[k]['Isucc'] for r in rows)/I:.4f} |")
