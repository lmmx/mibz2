#!/usr/bin/env python3
"""Price each sample group with the shared cost model (research/cost-map/plan.py predict):
the group's Open full-size blocks' counts, scaled to the benchmark's x1 decoded bytes (so a
'x4 corpus made of this group's blocks'), written as idea JSONs; plan.py does the pricing."""
import csv, json, subprocess, sys
from pathlib import Path
ROOT = Path(__file__).resolve().parents[3]
rows = list(csv.DictReader(open("results/blocks.tsv"), delimiter="\t"))
OUT_X1 = 209691304.0
def group(r):
    s, f = r["sample"], r["file"]
    return "A" if s == "bench1019" else "D" if s == "prefix1214" else ("B" if int(f[1:3]) % 2 else "C")
ideas = {}
for g in "ABCD":
    rs = [r for r in rows if group(r) == g and r["route"].startswith("open") and int(r["n"]) >= 800_000]
    S = lambda k: sum(int(r[k]) for r in rs)
    sc = OUT_X1 / S("out_bytes")
    c = {
        "n": S("n") * sc, "out_bytes": OUT_X1, "huff_syms": S("huff_syms") * sc,
        "mtf_runs": S("records") * sc, "m": S("m") * sc, "strips": S("strips") * sc,
        "steps": S("steps") * sc, "bands": S("bands") * sc, "long_spells": S("w17") * sc,
    }
    ideas[g] = c
    Path(f"results/idea-{g}.json").write_text(json.dumps({"name": f"group-{g}", "counts_override_x1": c}, indent=1))
    print(g, {k: round(v / OUT_X1, 5) for k, v in c.items()})
for mode in ("1t", "10t_stream", "10t_par_fused"):
    for g in "ABCD":
        out = subprocess.run([sys.executable, str(ROOT / "research/cost-map/plan.py"), "predict", "--mode", mode,
                              "--idea-json", str(Path(f"results/idea-{g}.json").resolve()), "--json"], capture_output=True, text=True, cwd=ROOT)
        if out.returncode:
            print(out.stderr[-2000:]); sys.exit(1)
        j = json.loads(out.stdout)
        Path(f"results/pred-{g}-{mode}.json").write_text(out.stdout)
        keys = [k for k in j if "wall" in k.lower() or "ms" in k.lower()][:8]
        print(mode, g, {k: j[k] for k in keys if not isinstance(j[k], (dict, list))})
