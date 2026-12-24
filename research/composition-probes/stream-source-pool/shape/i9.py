#!/usr/bin/env python3
"""bench-stream-pool-shape-i9: `i9.py run OUT INPUTS BIN_default BIN_jcc32`, `i9.py score OUT`.
README.md beside this file holds the cells, the rule and the predictions, frozen before any data.
The inputs, the decode, the interval, the running order and the rule at a placement are the earlier
runs' (../i9.py, ../gate/i9.py)."""
import importlib.util, json, sys
from pathlib import Path

_spec = importlib.util.spec_from_file_location("gate_i9", Path(__file__).resolve().parents[1] / "gate/i9.py")
gate = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(gate)
first, ROUNDS = gate.first, gate.ROUNDS
PRIMARY, GUARDS = gate.PRIMARY, gate.GUARDS

NEW, NEW_AT_20 = "pool-c6tsf", "pool-w10-c6tsf"
STEPS = ["pool-c6", "pool-c6t", "pool-c6tf"]  # (the last run's arm, and one change at a time)
# (build, placement, threads, inputs, arms), read by gate.run and gate.grid
gate.CELLS = [
    ("default", "all", 10, PRIMARY, ["serial", NEW]),
    ("jcc32", "all", 10, PRIMARY, ["serial", NEW]),
    ("default", "all", 10, GUARDS, ["serial", *STEPS, NEW]),
    ("default", "all", 10, ["zeros"], ["serial", NEW]),
    ("jcc32", "all", 10, ["text-x8", "pattern"], ["serial", NEW]),
    ("default", "pinned", 10, PRIMARY + GUARDS, ["serial", NEW]),
    ("default", "all", 8, PRIMARY + GUARDS, ["serial", NEW]),
    ("default", "all", 20, PRIMARY + GUARDS, ["serial", NEW_AT_20]),
]
gate.CAPS, gate.CAPS_AT_SIX = [], []  # (no cap is chosen: the primaries are timed with the arm judged)
PLACES = [("all", 10), ("pinned", 10), ("all", 8), ("all", 20)]


def verdict(c):
    """`c[(build, place, threads, input, arm)]` = arm/serial wall [ratio, low, high]"""
    lines, admitted = [], []
    for place, t in PLACES:
        mine = [(k[3], v) for k, v in c.items() if (k[1], k[2]) == (place, t) and k[4] in (NEW, NEW_AT_20)]
        no = gate.admits([v for n, v in mine if n in PRIMARY], [(n, v) for n, v in mine if n not in PRIMARY])
        lines.append(f"{place} {t}: {no or 'passes'}")
        admitted += [] if no else [f"{place}_{t}"]
    return lines, "ADMIT " + ",".join(admitted) if admitted else "NONE"


def score(out):
    rows = {}
    for l in (out / "rows.jsonl").open():
        r = json.loads(l)
        rows.setdefault((r["build"], r["place"], r["threads"], r["input"], r["arm"]), {})[r["round"]] = r
    text, cells = [], {}
    for build, place, t, n, arms in gate.grid():
        got = {a: rows.get((build, place, t, n, a), {}) for a in arms}
        if any(sorted(g) != list(range(ROUNDS)) for g in got.values()):
            raise SystemExit(f"incomplete cell {build} {place} {t} {n}")
        for a in arms[1:]:
            rs = {m: first.ratio(*([max(got[x][i][m], 1e-2 if m == "cpu" else 0) for i in range(ROUNDS)]
                                   for x in (a, "serial"))) for m in ("wall", "cpu", "rss")}
            cells[build, place, t, n, a] = rs["wall"]
            med = [sorted(got[x][i]["wall"] for i in range(ROUNDS))[ROUNDS // 2] * 1e3 for x in (a, "serial")]
            mib = max(got[a][i]["rss"] for i in range(ROUNDS)) - min(got["serial"][i]["rss"] for i in range(ROUNDS))
            text.append(f"{build:7} {place:6} {t:2} {n:13} {a:14} " + "  ".join(
                f"{m} {v[0]:.3f} [{v[1]:.3f}, {v[2]:.3f}]" for m, v in rs.items())
                + f"  {med[0]:.1f} vs {med[1]:.1f} ms, at most {mib / 1024:+.0f} MiB")
    lines, v = verdict(cells)
    text += [*lines, "VERDICT " + v]
    (out / "summary.txt").write_text("\n".join(text) + "\n")
    (out / "outcome.txt").write_text(text[-1] + "\n")
    print("\n".join(text))


if __name__ == "__main__":
    if sys.argv[1] == "run":
        gate.run(Path(sys.argv[2]), Path(sys.argv[3]), {"default": sys.argv[4], "jcc32": sys.argv[5]})
    else:
        score(Path(sys.argv[2]))
