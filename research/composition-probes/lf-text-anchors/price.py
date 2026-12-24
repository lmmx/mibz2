"""Screen costs per Open input byte, including a complete replacement envelope."""
import csv
import sys
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "cost-map"))
import plan

p = plan.CostPlanner(release="0.5.35")
x = p.predict(plan.IdeaSpec(name="control"), "10t_direct")
ms = {s: val["base_ms"] for s, val in x["stages"].items()}
wall = x["baseline"]["wall_ms"]
scale = p.c4["n"] / 1e6
kappa = x["predicted"]["kappa_worker"]
ft = p.rp["first_touch"]
touch = (ft["kernel_cycles_per_page"] + ft["user_cycles_per_page"]) * p.c4[
    "out_bytes_all"
] / ft["page_bytes"] / p.ghz_10t / 1e6
target = wall * 0.05 / kappa / (1 - plan.COMPOSITION_OVERLAP_ALPHA)
construction = sum(ms[s] for s in ["pass1", "elim_construct", "elimination", "elim_seal", "wiring"])
chase = ms["chase_or_walk"]
# Keep RLE1, CRC, first touch, frontend, fallback and unmodelled overhead.
# The fresh placement *stores* must still be funded inside the gross budget.
joint = (construction + chase + ms["spelling"] - touch - target) / scale
same = (construction + chase - target) / scale

def read(name):
    # A's first tail assertion pass was suspended within the level-32 timer.
    # Keep its counts in the archive. Every one agrees with the repeat (verify.py).
    if name == "distinct":
        name = "a-tail-check"
    rows = defaultdict(Counter)
    with (HERE / "data" / (name + ".tsv")).open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            rows[int(r["t"])].update({k: int(v) for k, v in r.items()})
    return rows

def table(name):
    a = read(name)
    n = a[1]["n"]
    assert len(a) == 9 and all(r["n"] == n for r in a.values())
    print(name, "n", n, "m", a[1]["m"], "output", a[1]["bytes"], "m/n", round(a[1]["m"]/n,5))
    print("t label/n plain/n single/n setup_max query_max final_only all_layers vm_build vm_find vm_emit vm_RLE vm_CRC vm_sum")
    layers = 0
    setup = a[1]["base_ns"]
    for t,b in sorted(a.items()):
        setup += b["layer_ns"]
        layers += b["labelled"]
        cost = [setup + b["dir_ns"],b["query_ns"],b["emit_ns"],b["settle_ns"],b["crc_ns"]]
        vals = [b[s]/n for s in ("labelled","plain","single")]
        vals.extend([joint*n/b["plain"],joint*n/b["queries"]])
        vals.extend((0.294 * r + 1.33 * b["queries"])/n for r in (b["plain"],layers))
        vals.extend(c/n for c in [*cost,sum(cost)])
        print(t, *(f"{v:.4f}" for v in vals))

if __name__=="__main__":
    print(f"×4 core-ms: construction {construction:.3f} chase {chase:.3f} touch {touch:.3f} target saving {target:.3f}")
    print(f"5% budgets ns/B: construction+queries (same spelling) {same:.4f}, incl new writer {joint:.4f}")
    for name in sys.argv[1:]:
        table(name)
