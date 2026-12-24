"""Insert layout instrumentation in a scratch copy of the audited replay."""

from pathlib import Path
import sys

root = Path(__file__).resolve().parent
w = root.parents[1] / "open_walk_skip"
tmp = Path(sys.argv[1])
tmp.mkdir(parents=True, exist_ok=True)


def save(source, target, edits):
    s = source.read_text()
    for a, b in edits:
        assert s.count(a) == 1, a
        s = s.replace(a, b)
    (tmp / target).write_text(s)


save(
    w / "lane_dictionary.hpp",
    "lane_dictionary.hpp",
    [
        ("struct Dictionary {", "struct Dictionary {\n    vector<array<int,3>> spans;"),
        ("++bands;", "++bands;spans.push_back({v.dst+off,width,h});"),
    ],
)
save(w / "lane_reuse.cpp", "lane_reuse.cpp", [])
# Reuse the same streaming group builder and validated local minimum map.
a = (root / "cover/cover.cpp").read_text()
b = (root / "minima/windows.cpp").read_text()
(tmp / "parts.hpp").write_text(
    "using namespace std; using U=uint32_t; using H16=uint16_t; using V=vector<int>;\n"
    "constexpr U tag=1u<<31;\n"
    + a[a.index("struct Group") : a.index("int readint")]
    .replace("H ", "H16 ")
    .replace("H(", "H16(")
    .replace("vector<H>", "vector<H16>")
    + "\nstruct Both {int m;const V& f;V g;};\n"
    + b[b.index("struct Map {") : b.index("struct Cache {")].replace(
        "const Graph& q", "const Both& q"
    )
)
save(
    w / "lane_scale.cpp",
    "lane_scale.cpp",
    [
        (
            "constexpr int slab=4096;",
            '#include "parts.hpp"\n#include "layout.hpp"\nconstexpr int slab=4096;',
        ),
        ("    const Graph& g;", "    const Graph& g;\n    Layout& layout;"),
        ("Scale(const Graph& graph,int k,", "Scale(const Graph& graph,Layout& test,int k,"),
        (": g(graph),width(k)", ": g(graph),layout(test),width(k)"),
        (
            "Charge h{miss(x/16),edges.miss(x/16)};\n        c.edge+=h.mixed;\n        edges.edge+=h.solo;",
            """Charge h{};
        auto visit=[&](int line){
            bool mixed=miss(line), solo=edges.miss(line);
            c.edge+=mixed;edges.edge+=solo;
            h.mixed|=mixed;h.solo|=solo;
        };
        layout.issue(x,visit);""",
        ),
        ("int h=g.dict.code[x];", "int h=layout.labels[x];"),
        ("auto& entry=g.dict.entries[h];", "auto& entry=g.dict.entries[g.dict.code[x]];"),
        (
            "for (int x : anchor) edge(x);\n        int k=0;",
            "for (int x : anchor) {edge(x);layout.toggle(x);}\n        int k=0;",
        ),
        (
            "for (int x : anchor) edge(x);\n        assert(steps",
            "for (int x : anchor) {edge(x);layout.toggle(x);}\n        assert(steps",
        ),
    ],
)
# Same minimum finder, with array references observed and audit work removed.
obs = b[b.index("struct Map {") : b.index("        // Independent direct window key.")]
obs = obs.replace(
    "const Graph& q,int d,bool dense)",
    "const Observed& q,int d,bool dense,V& trace,int label_base)",
)
obs = obs.replace("addr[x]=dense?", "trace.push_back(label_base+x/16);addr[x]=dense?")
assert "trace.push_back" in obs and "Observed" in obs
(tmp / "observed.inc").write_text(obs + "    }\n};\n")
