"""Generate two single-consumer builds from the verified weave.cpp.
The measured executable has no per-access counters or allocation hooks.
"""

from pathlib import Path

here = Path(__file__).resolve().parent


def generate(target):
    s = (here / "pair_transport/followup/weave.cpp").read_text()
    s = s[: s.index("// Oracle only.")]

    def before(token, code):
        nonlocal s
        assert s.count(token) == 1, token
        s = s.replace(token, code + "\n    " + token)

    def split(token, phase):
        before(token, 'END_PHASE("' + phase + '");')

    split("auto e=geo.overlay();", "geometry")
    split("auto& s=geo.s;", "refine")
    split("auto b=scan(s,e,phase);", "phase")
    split("vector<Site> z;", "scan")
    split("vector<pair<int,int>> patches;", "fringes")
    split("Meter meter;", "patch")
    split("sort(exits.begin()", "eliminate")
    split("struct Job {", "routes")
    split("while(!busy.empty())", "jobs")
    split("// Compare with the same list", "probes")
    split("auto selected=select_rows", "schedule_check")
    before(
        "auto selected=select_rows",
        """if(compact) {
        Packed product(edge,paired,root,m);
        END_PHASE("pack");
        string output=product.read(q.arena);
        END_PHASE("read_compact");
        return output;
    }""",
    )
    split("// The outer successor chain", "select")
    split("m.period=int(answer.size());", "read_bounded")
    s = s.replace(
        "    Packed product(edge,paired,root,m);\n    check(product.read(q.arena)==answer);", ""
    )
    assert s.count("Packed product(") == 1
    before("auto [l,r]=children[i-257];", "LOG(++grammar);")
    before("V stack{root};", "LOG(++roots);")
    before("answer+=step.text;", "LOG(literal(step.text));")
    before("text+=head[i];", "LOG(literal(tail[x]));")
    before("auto& a=records[i];", "LOG(++batches);")
    before("auto a=links[i];", "LOG(++batches);")
    before("auto& step=edge[a.parts[k]];", "LOG(++parts);")
    # Both readers consume a single full cycle on these inputs. Do not
    # synthesize the second product in either standalone measurement.
    target.write_text(
        (here / "meter.hpp").read_text() + "\n" + s + "\n" + (here / "main.inc").read_text()
    )
