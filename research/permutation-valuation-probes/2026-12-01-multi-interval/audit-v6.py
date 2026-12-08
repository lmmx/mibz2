#!/usr/bin/env python3
"""Read archived v6 tables against their frozen rule; never rerun timings."""
import hashlib
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / "research/permutation-constructor-probes/band-bipartite-f1a"


def tables(raw, label):
    section = next(part for part in raw.split("=== ") if part.startswith(label))
    summary, phases = section.split("--- Phase breakdown", 1)
    measured = {}
    phase = {}
    for line in summary.splitlines():
        line = re.sub(r"\(\s*([0-9]+\.[0-9]+)\.\.\s*([0-9]+\.[0-9]+)\)", r"(\1..\2)", line)
        fields = line.split()
        if fields and (fields[0].startswith("v") or fields[0].startswith("ctrl")):
            measured[fields[0]] = {
                "C": float(fields[1]), "CE": float(fields[3]),
                "range": tuple(map(float, re.findall(r"[\d.]+", fields[6].replace("..", " ")))),
                "vis": float(fields[7]), "oneuse": int(fields[11]), "peak": float(fields[12]),
            }
    for line in phases.splitlines():
        fields = line.split()
        if fields and (fields[0].startswith("v") or fields[0].startswith("ctrl")):
            phase[fields[0]] = {"census": float(fields[4]), "wire": float(fields[8]), "fallback": int(fields[12])}
    return measured, phase


all_rule1 = all_guard = True
records = {suffix: [] for suffix in ("B4_lit_only", "B2_compact")}
for build in ("baseline", "native"):
    path = SOURCE / f"data/heldout_v6_{build}.txt"
    raw = path.read_text()
    measured, phase = tables(raw, "HELDOUT wikidata[117..233] [COLD]")
    print(f"{build}: source SHA256={hashlib.sha256(path.read_bytes()).hexdigest()}")
    for suffix, limit in (("B4_lit_only", 1.025), ("B2_compact", 1.06)):
        current, previous = measured[f"v6_{suffix}"], measured[f"v5_{suffix}"]
        now, old = phase[f"v6_{suffix}"], phase[f"v5_{suffix}"]
        census = 1 - now["census"] / old["census"]
        wire = 1 - now["wire"] / old["wire"]
        scratch = previous["peak"] - current["peak"]
        rule1 = census >= 0.45 and wire >= 0.15 and scratch >= 400
        comparators = [measured[f"v{v}_{suffix}"] for v in (2, 3, 4, 5)]
        record = all(current["C"] < row["C"] and current["range"][1] < row["range"][0] for row in comparators)
        record &= all(current["peak"] < measured[f"v{v}_{suffix}"]["peak"] for v in (3, 4, 5))
        record &= current["vis"] <= limit * previous["vis"] and current["oneuse"] == now["fallback"] == 0
        all_rule1 &= rule1
        records[suffix].append(record)
        print(f"  {suffix}: census saving={100*census:.3f}%, wire saving={100*wire:.3f}%, scratch saving={scratch:.1f}KiB; Rule1={rule1}; C={current['C']} range={current['range']} vs v5 C={previous['C']} range={previous['range']}; Rule2 cell={record}")
        for name in ("guard_runs", "guard_random"):
            label = "GUARD runs (8x200k) [WARM]" if name == "guard_runs" else "GUARD random (8x100k forced) [WARM]"
            guards, guard_phase = tables(raw, label)
            guard, control = guards[f"v6_{suffix}"], guards["ctrl_fwd"]
            passed = guard["oneuse"] == 0 and guard_phase[f"v6_{suffix}"]["fallback"] == 8
            if name == "guard_runs":
                passed &= guard["C"] <= 1.05 * control["C"]
            all_guard &= passed
            print(f"    {name}: C={guard['C']} control={control['C']} fallback={guard_phase[f'v6_{suffix}']['fallback']}; pass={passed}")
    print(f"  4-lane control C+E={measured['ctrl_fwd_4lane']['CE']}")
all_record = any(all(cells) for cells in records.values())
print(f"\nRule1 all required cells={all_rule1}: REFUTED under the frozen otherwise clause")
print(f"Rule2 cross-build record={all_record}: NOT ESTABLISHED")
print(f"Rule3 guards={all_guard}")
assert not all_rule1 and not all_record and all_guard
print("Rule5: no unchanged rerun to turn an overlap or miss into a pass")
