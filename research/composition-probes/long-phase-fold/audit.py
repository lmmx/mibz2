"""Cost sensitivity only. The frozen STOP is in score.py's output."""
import csv
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, "research/cost-map")
from plan import CostPlanner, IdeaSpec, OUT_BYTES_X4, apply_composition_overlap

p = CostPlanner(release="0.5.35")
mode = "10t_direct"
base = p.predict(IdeaSpec(name="audit"), mode=mode)
wall = base["baseline"]["wall_ms"]
k = base["predicted"]["kappa_worker"]
table = p._base_stage_table(mode)
weights = table["spelling"]["weights"]
row = table["spelling"]["ns"] * weights["m"]
long = base["stages"]["spelling"]["base_ms"] * 1e6 * weights["long_spells"] / (4*p.c1["long_spells"])
crc = table["crc"]["ns"]
copy = p.atlas_primitives["word_copy_chunk32_byte"]["ns_10t"]
path = Path(__file__).resolve().parent
with (path / "core.tsv").open() as f:
    old = list(csv.DictReader(f, delimiter="\t"))
with (path / "audit.tsv").open() as f:
    audit = list(csv.DictReader(f, delimiter="\t"))
assert len(old) == 233
for a, b in zip(old, audit, strict=True):
    assert a == {key:b[key] for key in a}
    assert int(b["max_probes"]) <= 32 and int(b["cap_hits"]) == 0

for split in ("dev", "held", "all"):
    rows = [r for r in audit if r["split"] == split or split == "all"]
    c = Counter()
    for r in rows:
        c.update({key:int(v) for key,v in r.items() if key not in ("split", "block")})
    print(split, *[f"{a}={c[a]}" for a in ("probes", "adjacent", "marks_in_tile")],
          *[f"{a}={max(int(r[a]) for r in rows)}" for a in ("max_probes", "max_groups", "peak_marks")])
    h, b = c["hits"], c["misses"]
    alpha = OUT_BYTES_X4 / c["out"]
    gross = (row + long)*h + crc*64*c["hit_groups"]
    tags = 4096*4*len(rows) + 4*(c["probes"] + b)
    records = 64*b + (64+16+2*8)*h
    # Existing first touch, tile seeds, finalisation, short gaps, non-hit spelling,
    # all other CRC, construction, fallback and delivery remain in the baseline.
    work = {
        "copy": copy*c["hit_bytes"],
        "build": crc*64*c["built_groups"],
        "jump": crc*64*h,
        "metadata": (copy/2)*(tags + records),
        "control": (c["long"] + c["edits"] + c["eligible"] + c["probes"] + h + c["tiles"]) / p.ghz_10t,
    }
    print(f"tag_bytes={tags} record_bytes={records} final_table_bytes={c['tails']}")
    print(f"ns gross={gross:.0f}", *[f"{a}={v:.0f}" for a,v in work.items()])
    for label, cost in [("construction_only", work["build"]), ("all", sum(work.values()))]:
        delta = (gross - cost)*k*alpha/1e6
        adj, _ = apply_composition_overlap(wall, wall-delta)
        print(f"{label} gain={wall-adj:.5f} ms ({1-adj/wall:.4%})")
