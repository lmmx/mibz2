"""Patch only scratch copies of the established M2 reference."""

from pathlib import Path
import sys, subprocess

d = Path("docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/reread")
tmp = Path(sys.argv[1])
subprocess.run([sys.executable, "-B", d / "prepare.py", tmp], check=True)


def rewrite(name, out, edits):
    s = (tmp / name).read_text()
    for a, b in edits:
        assert s.count(a) == 1, a
        s = s.replace(a, b)
    (tmp / out).write_text(s)


rewrite(
    "lane_dictionary.hpp",
    "lane_dictionary.hpp",
    [
        (
            "vector<array<int,3>> spans;",
            """vector<array<int,3>> spans;
    vector<int> by_bottom;""",
        ),
        (
            "auto i=sides[0].begin();",
            """vector<int> first_band(nodes.size(),-1),many(nodes.size());
        auto i=sides[0].begin();""",
        ),
        (
            "++bands;spans.push_back",
            """if(!many[*i]++)first_band[*i]=bands;
                ++bands;spans.push_back""",
        ),
        (
            "assert(i==sides[0].end() && !off);",
            """assert(i==sides[0].end() && !off);
        int cursor=0;
        for(int id:sides[1]) {
            assert(many[id]);
            for(int k=0;k<many[id];k++) {
                int j=first_band[id]+k;
                assert(spans.at(j)[0]==cursor);
                cursor+=spans[j][1];
                by_bottom.push_back(j);
            }
        }
        assert(cursor==m && by_bottom.size()==spans.size());""",
        ),
    ],
)
# Anchor order is the old rank order mapped to new physical slots.
# g.m is still the allocated extent. Exact shortened step count checked by caller.
rewrite(
    "lane_scale.cpp",
    "ordinal_scale.cpp",
    [
        ("anchor[a]=(g.mark+a*g.m/segments)%g.m;", "anchor[a]=g.anchor[a];"),
        ("assert(steps==g.m && chunks", "assert(steps<=g.m && chunks"),
    ],
)
