"""Build a scratch twin of the lane oracle. Print one row per block."""

import csv
from pathlib import Path
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
base = here.parents[2]
w = base / "open_walk_skip"


def replace(needle, sub):
    global s
    assert s.count(needle) == 1, needle
    s = s.replace(needle, sub)


s = (w / "lane_dictionary.hpp").read_text()
replace(
    "struct Dictionary {",
    """struct Dictionary {
    int strict_steps[2]{},strict_phases[2]{},strict_rotations[2]{},strict_single[2]{},combined=0;
    int strict_wrapped=0,strict_reentry=0;
    int steps=0,batches=0,singles=0,max_batch=0,rotations=0,wrapped=0,ties=0,short_rules=0,rotated_ties=0,direct_sets=0;""",
)
needle = "        for (int rem=c.n; rem;) {"
replace(needle, '#include "streak.inc"\n' + needle)
needle = "            nodes[loser].id=join(a.id,b.id);"
replace(
    needle,
    needle
    + """
            assert((trace.at(checked++)==Step{x,y,a.w,b.w,nodes[loser].id}));""",
)
needle = "        rules=int(r.size())-257;"
replace(
    needle,
    """        assert(checked==steps);
        for(int side:{0,1}) {
            int p=nil;
            for(int x:sides[side]) {
                assert(next[p][side]==x && prev[x][side]==p);
                p=x;
            }
            assert(next[p][side]==nil && prev[nil][side]==p);
        }
        assert(rules2.size()==r.size());
        for(size_t i=0;i<r.size();++i)
            assert(r[i].x==rules2[i].x && r[i].y==rules2[i].y && r[i].len==rules2[i].len);
        for(size_t i=0;i<nodes.size();++i)
            assert(nodes[i].id==batched[i].id && nodes[i].w==batched[i].w);
"""
    + needle,
)
with tempfile.TemporaryDirectory() as name:
    t = Path(name)
    (t / "lane_dictionary.hpp").write_text(s)
    (t / "lane_reuse.cpp").write_bytes((w / "lane_reuse.cpp").read_bytes())
    subprocess.run(
        [
            "g++",
            "-std=c++17",
            "-O3",
            "-I",
            t,
            "-I",
            here,
            "-I",
            base / "bwt_surface_and_output_cuts/grammar",
            here / "streak.cpp",
            "-o",
            t / "streak",
        ],
        check=True,
    )
    rows = subprocess.check_output([t / "streak", *sys.argv[1:]], text=True)
rec = list(csv.DictReader(rows.splitlines()))
with (w / "lane_scale.csv").open() as f:
    refs = [row for row in csv.DictReader(f) if row["k"] == "4"]
assert len(rec) == len(refs) == 233
for p, q in zip(rec, refs):
    assert all(p[k] == q[k] for k in ("block", "crc", "m"))
    v = {k: int(x) for k, x in p.items()}
    assert v["steps"] == v["ties"] + v["strict_x"] + v["strict_y"]
    assert v["batches"] == v["phases_x"] + v["phases_y"] + v["ties"] - v["combined"]
assert sum(int(p["phases_x"]) + int(p["phases_y"]) for p in rec) == 657825
with (here.parents[1] / "rounds/stock/open.csv").open() as f:
    for r in csv.DictReader(f):
        p = rec[int(r["block"])]
        assert all(p[k] == r[k] for k in ("steps", "rules", "bands"))
        assert int(p["ties"]) == int(r["cuts"])
sys.stdout.write(rows)
