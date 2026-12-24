"""Build a scratch variant of the M2 replay. Run joint/prepare.py first."""

from pathlib import Path
import sys

d = Path(sys.argv[1])
s = (d / "ordinal_scale.cpp").read_text()


def edit(a, b):
    global s
    assert s.count(a) == 1, a
    s = s.replace(a, b)


edit(
    "struct Scale {",
    """#include "valleys.hpp"
struct Scale {
    const Packets* packets=nullptr;""",
)
edit(
    "layout.issue(x,visit);",
    """if (packets) visit(x/(64/packets->stride));
        else layout.issue(x,visit);""",
)
edit("void write(int i, int x)", "void emit(int i, int h, bool start)")
edit("int h=layout.labels[x];", "")
edit("g.dict.entries[g.dict.code[x]]", "g.dict.entries[h]")
edit("n>16 && bar[x]<0", "n>16 && !start")
edit(
    "write(i,x);",
    """if(packets) {
            auto p=packets->read(x);
            assert(p.id==g.f[x]);
            for(int j=0;j<p.n;j++) emit(i,p.h[j],!j && bar[x]>=0);
        } else emit(i,layout.labels[x],bar[x]>=0);""",
)
assert s.count("edge(x);layout.toggle(x);") == 2
s = s.replace("edge(x);layout.toggle(x);", "if(!packets){edge(x);layout.toggle(x);}")
(d / "valley_scale.cpp").write_text(s)
