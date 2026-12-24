"""Sibling span tags priced by #4010's frozen copy scheme (holes.py `copies()`), counts from results/census-*.txt.

Run from the repository root: python3 research/composition-probes/sibling-span-tags/price.py
"""
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "explorations/synth-operation-holes"))
import holes  # noqa: E402

N = holes.N


def counts(path, mode):
    t = (HERE / path).read_text()
    line = next(l for l in t.splitlines() if l.startswith(mode))
    g = lambda k: int(re.search(k + r" (\d+)", line).group(1))  # noqa: E731
    return dict(chased=g("link reads"), spelled=g("spelled"), n_copies=g("copies"), copied_bytes=g("bytes copied"),
                records=g("records"))


def main():
    assert N["m"] == 26_567_581, N["m"]
    cand = {
        "T_twin_lanes (#4010)": dict(chased=20_188_594, spelled=19_771_306, n_copies=417_288, copied_bytes=44_441_545),
        "tags_death_lanes": counts("results/census-death.txt", "twelve lanes"),
        "tags_wider_lanes": counts("results/census-wider.txt", "twelve lanes"),
    }
    out = {}
    for name, r in (("direct", holes.Route("10t_direct")), ("par_fused", holes.Route("10t_par_fused"))):
        row = {"bar": round(r.bar, 2)}
        for cn, a in cand.items():
            a = {k: v for k, v in a.items() if k != "records"}
            saved, added, net = holes.copies(r, absorbed=N["m"] - a["chased"], **a)
            row[cn] = dict(saved=saved, added=added, net=net, allowed=round(net - r.bar, 2),
                           chased_fraction=round(a["chased"] / N["m"], 4))
        out[name] = row
    print(json.dumps(out, indent=1))
    (HERE / "results/price.json").write_text(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main()
