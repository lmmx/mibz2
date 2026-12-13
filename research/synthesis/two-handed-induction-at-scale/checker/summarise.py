"""Summarise data/blocks.jsonl against the recorded control and apply the frozen decision rule (README §5).

Usage: python3 summarise.py BLOCKS.jsonl CLOSURE_WIKIDATA.jsonl
"""

import json, statistics, sys

rows = [json.loads(l) for l in open(sys.argv[1])]
rec = {d["block"]: d for d in map(json.loads, open(sys.argv[2]))}
assert len(rows) == 233 == len(rec), (len(rows), len(rec))
F = ["steps", "paid", "floor", "left", "left_paid", "tests", "pushes", "ns"]

# validity: the control reproduces policy 1 (reducing_then_largest_cell) exactly
bad = [
    d["block"]
    for d in rows
    if d["R"][0] != rec[d["block"]]["reducing_then_largest_cell"][0]
    or d["R"][2] != rec[d["block"]]["floor"]
    or d["R"][5] != rec[d["block"]]["reducing_then_largest_cell"][2]
]
print(
    f"blocks {len(rows)}; control R == recorded policy 1 (steps, floor, tests) on {len(rows) - len(bad)}/233"
    + (f"; MISMATCH {bad}" if bad else "")
)
assert not bad
ARMS = [a for a in ("R", "F2", "T2", "RW", "T2W") if a in rows[0]]
for arm in ARMS:
    assert all(d[arm][2] == d["R"][2] and d[arm][0] >= d[arm][2] for d in rows)

r = sum(d["runs"] for d in rows)
n = sum(d["n"] for d in rows)
floor = sum(d["R"][2] for d in rows)
print(f"rows {n:,}; runs r {r:,}; floor r2-1 {floor:,} = {floor / r:.4f}r")
print()
print(
    "arm  S/r     U/r     U total    med U/r  U=0  improved/worse vs R  left moves  left paid/paid  tests/step  pushes/step  ns/step  time/R"
)
base = {}
for arm in ARMS:
    v = {f: sum(d[arm][i] for d in rows) for i, f in enumerate(F)}
    U = v["paid"]
    base.setdefault("U", U)
    base.setdefault("ns", v["ns"])
    med = statistics.median(d[arm][1] / d["runs"] for d in rows)
    zero = sum(d[arm][1] == 0 for d in rows)
    imp = sum(d[arm][1] < d["R"][1] for d in rows)
    wor = sum(d[arm][1] > d["R"][1] for d in rows)
    print(
        f"{arm:4} {v['steps'] / r:.4f}  {U / r:.4f}  {U:>9,}  {med:.4f}   {zero:3}  {imp:3}/{wor:<3}               "
        f"{v['left'] / v['steps']:.4f}      {(v['left_paid'] / U if U else 0):.4f}          "
        f"{v['tests'] / v['steps']:.3f}       {v['pushes'] / v['steps']:.3f}        {v['ns'] / v['steps']:.1f}    {v['ns'] / base['ns']:.3f}"
    )
    base[arm] = U

print(
    "(RW, T2W: post-data attribution arms, participant-end wake added; not part of the frozen rule)"
)
print()
dF2 = (base["R"] - base["F2"]) / r
dT2 = (base["R"] - base["T2"]) / r
best, d = max((("F2", dF2), ("T2", dT2)), key=lambda t: t[1])
print(f"U(R) - U(F2) = {dF2:.4f}r; U(R) - U(T2) = {dT2:.4f}r; threshold 0.005r")
verdict = "MEASURABLE" if d >= 0.005 else ("SLIGHT" if d > 0 else "NONE")
print(
    f"VERDICT: {verdict} (best arm {best}, U {base[best] / r:.4f}r against {base['R'] / r:.4f}r, "
    f"{100 * (base['R'] - base[best]) / base['R']:.1f}% of the control's excess removed)"
)
