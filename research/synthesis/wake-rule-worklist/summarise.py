"""Summarise data/wikidata.jsonl (T10, wake rule in the Rust worklist).

Field layout per policy (wake_orders.rs.txt): NAME = [steps, paid steps, ready-list tests,
tests that found a free step, ends parked, steps where the last left off, heap selections];
NAME_width = [W peak, touched peak, letters at W peak, letters at the first heap selection,
non-trivial letters there, W there]; NAME_audit = [paid heap selections, heap selections taken
while some coincidence was free, free coincidences summed over those selections, steps at the
first heap selection, wake re-tests, global audits].
"""

import json
import statistics as st
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
REC = ROOT / "docs/journal/monodromy/2026-11-15-width-orders"


def load(p):
    """Read a JSON-lines file keyed by block."""
    return {d["block"]: d for d in map(json.loads, open(p))}


rows = sorted(load(sys.argv[1]).values(), key=lambda d: d["block"])
rec = load(REC / "closure_wikidata.jsonl")
conf = load(REC / "confluence_wikidata.jsonl")
R = sum(d["runs"] for d in rows)
F = sum(d["floor"] for d in rows)
print(f"blocks {len(rows)}  runs r = {R}  floor (r2 - 1) = {F} = {F / R:.4f} r")
for name in ("reducing_then_right", "reducing_then_largest_cell"):
    bad = sum(
        d[name] != rec[d["block"]][name] or d[name + "_width"] != rec[d["block"]][name + "_width"]
        for d in rows
    )
    print(
        f"replicates archived {name} (all seven counts and six width fields): {len(rows) - bad}/{len(rows)} blocks"
    )
print()
print(
    "policy                     S          S/r     S/r med  U=paid   U/r     heap sel  paid  sel.with.free  free.missed  closure.steps  =global  letters=global  tests/step  wakes/free"
)
for name in (
    "reducing_then_right",
    "wake_then_right",
    "ends_only_then_right",
    "reducing_then_largest_cell",
    "wake_then_largest_cell",
    "ends_only_then_largest_cell",
):
    S = sum(d[name][0] for d in rows)
    U = sum(d[name][1] for d in rows)
    H = sum(d[name][6] for d in rows)
    a = [d[name + "_audit"] for d in rows]
    cl = sum(x[3] for x in a)
    ok = sum(d[name + "_audit"][3] == conf[d["block"]]["steps"][0] for d in rows)
    lok = sum(d[name + "_width"][3] == conf[d["block"]]["letters"][0] for d in rows)
    med = st.median(d[name][0] / d["runs"] for d in rows)
    tests = sum(d[name][2] for d in rows) / S
    wk = sum(x[4] for x in a) / (S - U)
    blk = sum(x[1] > 0 for x in a)
    print(
        f"{name:26} {S:9d}  {S / R:.4f}  {med:.4f}  {U:7d}  {U / R:.4f}  {H:8d}  {sum(x[0] for x in a):7d}  {sum(x[1] for x in a):9d}  {sum(x[2] for x in a):11d}  {cl:10d} {cl / R:.4f}  {ok:3d}  {lok:3d}  {tests:.3f}  {wk:.3f}  blocks.with.a.miss {blk}"
    )
print()
for old, new in (
    ("reducing_then_largest_cell", "wake_then_largest_cell"),
    ("reducing_then_right", "wake_then_right"),
):
    du = [d[new][1] - d[old][1] for d in rows]
    rel = [(d[new][1] - d[old][1]) / d[old][1] for d in rows]
    w0 = st.median(d[old + "_width"][0] / d["runs"] for d in rows)
    w1 = st.median(d[new + "_width"][0] / d["runs"] for d in rows)
    print(
        f"{new} vs {old}: paid per block fewer {sum(x < 0 for x in du)}, equal {sum(x == 0 for x in du)}, more {sum(x > 0 for x in du)}; "
        f"change min {min(du)} median {st.median(du):g} max {max(du)}; relative min {min(rel):.3f} median {st.median(rel):.3f} max {max(rel):.3f}; W/r median {w1:.4f} vs {w0:.4f}"
    )
