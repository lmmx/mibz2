"""Paper screen against the shipped fresh direct profile. No timing."""
import csv
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, "research/cost-map")
from plan import CostPlanner, IdeaSpec, OUT_BYTES_X4, apply_composition_overlap

p = CostPlanner(release="0.5.35")
mode = "10t_direct"
base = p.predict(IdeaSpec(name="phase"), mode=mode)
wall = base["baseline"]["wall_ms"]
k = base["predicted"]["kappa_worker"]
table = p._base_stage_table(mode)
weights = table["spelling"]["weights"]
row = table["spelling"]["ns"] * weights["m"]
long = base["stages"]["spelling"]["base_ms"] * 1e6 * weights["long_spells"] / (4*p.c1["long_spells"])
crc = table["crc"]["ns"]
copy = p.atlas_primitives["word_copy_chunk32_byte"]["ns_10t"]
print(f"mode={mode} wall={wall:.6f} ms k={k:.6f} row={row:.6f} long={long:.6f} crc={crc:.6f} copy={copy:.6f}")

path = Path(__file__).resolve().parent
with (path / "core.tsv").open() as f:
    data = list(csv.DictReader(f, delimiter="\t"))
assert len(data) == 233
for split in ("dev", "held", "all"):
    rows = [r for r in data if r["split"] == split or split == "all"]
    c = Counter()
    for r in rows:
        c.update({key: int(v) for key, v in r.items() if key not in ("split", "block")})
    assert c["long"] == sum(c[f"entry{i}"] for i in range(5))
    factor = OUT_BYTES_X4 / c["out"] * k / 1e6
    print(f"\n{split} blocks={len(rows)}", *[f"{a}={v}" for a, v in sorted(c.items())])

    def credit(case, saved_ns, overlap=True):
        gain = factor * saved_ns
        adj, _ = apply_composition_overlap(wall, wall-gain) if overlap else (wall-gain, 0)
        print(f"{case}: raw={gain:.5f} ms ({gain/wall:.4%}), adjusted={wall-adj:.5f} ms ({1-adj/wall:.4%})")
        return 1-adj/wall

    gross = (row + long)*c["hits"] + crc*64*c["hit_groups"]
    credit("ignoring seed", (row + long)*c["relaxed_hits"] + crc*64*c["relaxed_groups"])
    credit("CRC only", crc*64*c["hit_groups"], False)
    ceiling = credit("optimistic", gross)
    if split == "held" and ceiling < .01:
        print("STOP before native implementation")
