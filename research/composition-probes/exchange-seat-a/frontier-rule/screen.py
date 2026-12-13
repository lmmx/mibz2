"""Screen every state rule (rules.py) adversarially, not just on the named families.

For each of the 256 rules: worst excess over 3m/4 on (a) the named valid families at
scale 64 (rules.py `score`, per pair), (b) all endpoint-fixed tapes with 16 pairs,
(c) a short climb at 128 pairs from all-zero and from raw 1110/1100 (2 seeds each,
60 steps per site). A rule that is legal *and* uniformly at most 3N/8 + o(N) must keep
(b) and (c) bounded, which the per-pair (c) column tests at one size.
"""
from itertools import product
from multiprocessing import Pool
from pathlib import Path
from random import Random
from runpy import run_path

HERE = Path(__file__).resolve().parent
RULES = run_path(str(HERE / "rules.py"))
STATES, READ = RULES["STATES"], RULES["read_rule"]
FAMS = RULES["families"](64)


def climb(rule, m, start, seed, steps):
    rng = Random(seed)
    bits = [int("11101100"[i % 8]) for i in range(m)] if start else [0] * m
    bits[0] = bits[-1] = 1
    q = READ(bits, rule)[0]
    for _ in range(steps):
        old = bits[:]
        if rng.random() < 0.5:
            j = rng.randrange(1, m - 1); bits[j] ^= 1
        else:
            for j in rng.sample(range(1, m - 1), 2): bits[j] ^= 1
        q2 = READ(bits, rule)[0]
        if q2 >= q: q = q2
        else: bits = old
    return q - 3 * m / 4


def evaluate(name):
    rule = dict(zip(STATES, name))
    fam, _ = RULES["score"](rule, FAMS)
    ex16 = max(READ((1, *c, 1), rule)[0] for c in product((0, 1), repeat=14)) - 12
    cl = max(climb(rule, 128, s, 7 * k + s, 60 * 128) for s in (0, 1) for k in (1, 2))
    return name, fam, ex16, cl


if __name__ == "__main__":
    names = ["".join(c) for c in product("MB", repeat=8)]
    with Pool() as pool:
        rows = pool.map(evaluate, names)
    rows.sort(key=lambda r: (max(r[2], r[3] / 8), r[1]))
    print("rule      family worst/pair   exhaustive m=16 excess   climb m=128 excess")
    for nm, fam, e, c in rows[:15]:
        print(f"{nm}  {fam:+.5f}            {e:+6.2f}                 {c:+6.1f}")
    print("...")
    for nm, fam, e, c in rows:
        if nm in ("MMMMMMMM", "BMBBBBBB"):
            print(f"{nm}  {fam:+.5f}            {e:+6.2f}                 {c:+6.1f}   <- {'Smart LTR' if nm[0]=='M' and nm=='MMMMMMMM' else 'R*'}")
    print("\nAll rules: name family exh16 climb128")
    for nm, fam, e, c in rows:
        print(f"  {nm} {fam:+.5f} {e:+.2f} {c:+.1f}")
    passing = [r for r in rows if r[1] <= 0]
    print(f"\n{len(passing)} rules pass the families; least adversarial excess among them: m=16 {min(r[2] for r in passing):+.2f}, climb {min(r[3] for r in passing):+.1f}")
    robust = [r for r in rows if r[2] <= 0 and r[3] <= 2]
    print(f"{len(robust)} rules are robust (m=16 <= 0, climb <= +2); best family score among them: {min(r[1] for r in robust):+.5f}")
    ok = [r for r in rows if r[1] <= 0 and r[2] <= 0 and r[3] <= 2]
    print(f"\nRules at or below 3m/4 on the families AND within +0 (m=16 exhaustive) and +2 (m=128 climb): {len(ok)}")
    for r in ok: print("  ", r[0], f"{r[1]:+.5f} {r[2]:+.2f} {r[3]:+.1f}")
