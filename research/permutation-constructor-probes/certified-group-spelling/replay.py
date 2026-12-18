"""Replay the unchanged scalar and Horizon checks, instrumenting accepted groups."""
import argparse
import csv
import hashlib
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

here = Path(__file__).resolve().parent
base = here.parents[2] / "docs/journal/2026-12-08-routing-and-spelling"
horizon = base / "allsup_symmetry/horizon"
parser = argparse.ArgumentParser()
parser.add_argument("windows", type=Path)
parser.add_argument("--six", action="store_true")
parser.add_argument("--events", type=Path, help="full pinned Rust observation from absorb/trace.py")
args = parser.parse_args()
if args.events:
    assert not args.six, "stream comparison consumes all 233 blocks in order"
    with args.events.open("rb") as src:
        assert hashlib.file_digest(src, "sha256").hexdigest() == "d7e690cafe0c994cbe8976a5a63971de2dfe6881bed6107b4c3f08ba9665a6cb"
    os.environ["SPELLING_RUST_EVENTS"] = str(args.events.resolve())
else:
    os.environ.pop("SPELLING_RUST_EVENTS", None)

def replace(s, before, after):
    assert s.count(before) == 1, before
    return s.replace(before, after)

with TemporaryDirectory() as temp:
    root = Path(temp)
    local = root / "allsup_symmetry/horizon"
    local.mkdir(parents=True)
    for name in ("open_walk_skip", "bwt_surface_and_output_cuts"):
        (root / name).symlink_to(base / name)
    (local.parent / "leap").symlink_to(horizon.parent / "leap")
    suffix = (horizon / "suffix.hpp").read_text()
    suffix = replace(suffix, "static Info sweep", 'static int block_id;\n#include "census.hpp"\nstatic Info sweep')
    suffix = replace(suffix, "Info h;", "Info h; Spelling spelling(rules,n,m);")
    suffix = replace(suffix, "int before=int(generated.size());",
                     "int before=int(generated.size());\n        spelling.group(cells,k,before,h.steps,h.groups-1,block_id);")
    suffix = replace(suffix, "return h;", "spelling.finish(block_id,h.steps); return h;")
    (local / "suffix.hpp").write_text(suffix)
    (local / "census.hpp").symlink_to(here / "census.hpp")
    cols = (horizon / "columns.inc").read_text()
    cols = replace(cols, next(line for line in cols.splitlines() if 'cout<<"block,' in line),
                   '    cout<<"block,multi,metric,count\\n";')
    indices = [row["block"] for row in csv.DictReader((horizon.parent / "input.csv").read_text().splitlines())]
    selected = " || ".join("block==" + index for index in indices) if args.six else "true"
    cols = replace(cols, "for(int limit:{0,8,16,24,32})test(c,limit,block,true);",
                   f"block_id=block; if({selected}) test(c,16,block,false);")
    (local / "columns.inc").write_text(cols)
    (local / "run.py").write_text((horizon / "run.py").read_text())
    subprocess.run([sys.executable, "-B", local / "run.py", args.windows.resolve()], check=True)
