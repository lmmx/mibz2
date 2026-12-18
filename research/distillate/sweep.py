"""Run a projector over every dumped Open block: record each block's walk (distillate walk),
project it, keep the projector's TSV rows, and delete the log.

    python3 sweep.py DUMPS SOURCE OUT.tsv footprint
    python3 sweep.py DUMPS SOURCE OUT.tsv latency [projector options...]

DUMPS holds blockID.walk and blockID.out from recorder/distill_dump_driver.rs. Output: one row
per block and stage, with the block id and its retained rows first.
"""

import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
DIST = HERE / "target/release/distillate"
PROJ = HERE.parent / "projectors/target/release/projectors"

dumps, source, out, mode, *opts = sys.argv[1:]
blocks = sorted(int(p.stem[5:]) for p in Path(dumps).glob("block*.walk"))
rows, header = [], None
with tempfile.TemporaryDirectory() as tmp:
    log = Path(tmp) / "b.dstl"
    for b in blocks:
        w = Path(dumps) / f"block{b}.walk"
        rec = subprocess.run([DIST, "walk", w, Path(dumps) / f"block{b}.out", log, source], capture_output=True, text=True, check=True)
        m = rec.stdout.split("\t")[2]
        p = subprocess.run([PROJ, mode, *opts, log], capture_output=True, text=True, check=True).stdout
        table = [l for l in p.splitlines() if l and not l.startswith("#") and not l.startswith("##")]
        if mode == "footprint":
            cut = next(i for i, l in enumerate(table) if l.startswith("region\t"))
            table = table[:cut]
        hdr, body = table[0], table[1:]
        header = header or "block\tm\t" + hdr
        rows += [f"{b}\t{m}\t{l}" for l in body if l.split("\t")[0] not in ("work", "span", "estimate", "mean L1 misses in flight while any")]
        if mode == "latency":
            kv = {l.split("\t")[0]: l.split("\t")[1] for l in p.splitlines() if l.split("\t")[0] in ("span", "estimate")}
            rows.append(f"{b}\t{m}\tWALK\t{kv['span']}\t{kv['estimate']}")
Path(out).write_text(header + "\n" + "\n".join(rows) + "\n")
print(f"{len(blocks)} blocks -> {out}")
