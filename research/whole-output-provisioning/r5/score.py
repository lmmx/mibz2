#!/usr/bin/env python3
"""score.py smoke ROWS EXPECTED | judge ROWS EXPECTED

`judge` applies r4's registered rules, by r4's own code, to r5's rows, and adds one rule and one
comparison (README.md). The arms that r5 leaves out are given 0.5.35's rows, so that r4's code runs
unchanged; whatever would rest on them is not printed. Exit 1 and `VOID` if a row fails its checks.
"""

import importlib.util
import json
import sys
from pathlib import Path

# (r4's file has this one's name)
_spec = importlib.util.spec_from_file_location(
    "r4_score", Path(__file__).resolve().parents[1] / "r4" / "score.py"
)
r4 = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(r4)

BASE, READER = r4.BASE, "reader"
WANT = {c: [BASE, *["api"] * (c not in r4.ORDERS), "into", "plain", READER] for c in r4.WANT}
LEFT_OUT = ("api", "bare", "once")


def faults(rows: list[dict], expected: dict, i9: bool) -> list[str]:
    r4.WANT.update({c: [a for a in v if a != READER] for c, v in WANT.items()})
    bad = r4.faults([r for r in rows if r["arm"] != READER], expected, i9)
    seen: dict = {}
    for r in rows:
        key = (r["cell"], r["round"])
        seen.setdefault(key, []).append(r["arm"])
        if r["arm"] != READER:
            continue
        where, few = f"{r['cell']} reader round {r['round']}", r["cell"] in r4.FEW
        for c in r["calls"]:
            if [c["out"], c["hash"]] != expected.get(r["files"][c["file"]]):
                bad.append(f"{where}: {r['files'][c['file']]} is not libbzip2's bytes")
        if i9 and (r["route"] is not None or r["workers"] != (4 if few else 10)):
            bad.append(f"{where}: {r['workers']} threads, route {r['route']}")
    for (cell, k), arms in seen.items():
        if sorted(arms) != sorted(WANT[cell]):
            bad.append(f"{cell} round {k}: arms {sorted(arms)}")
    return bad


def classify(g: dict) -> list[tuple[str, str, list[str]]]:
    """r4's questions on r5's rows, then `decode_parallel` on the general route by r4's rule 1."""
    full = {}
    for key, d in g.items():
        full[key] = dict(d)
        for k in {k for k, _ in d}:
            for a in LEFT_OUT:
                full[key].setdefault((k, a), d[k, BASE])
    out = []
    for q, cls, why in r4.classify(full):
        kept = [w.split("; bare")[0] for w in why if "made, used and released" not in w]
        out.append((q, cls, kept))
    x4, mixed, text = r4.FEW
    d = {c: g["default", c] for c in r4.FEW}

    def api(cells: list[str]) -> dict:
        both = (("first call", r4.first, 1.02), ("later calls", r4.call, 1.01))
        return {f"{c}, {w}": (r4.ratio(d[c], "api", f), by) for c in cells for w, f, by in both}

    n = len({k for k, _ in d[text]})
    out.append(("decode_parallel, general route", *r4.bounded(api([x4, mixed]), api([text]), n, "UNCHANGED")))  # fmt: skip
    return out


def compare(g: dict) -> None:
    """`into` over the reader: research, no class."""
    print("\n### `into` against the in-memory reader and a reused `Vec`: ratio to the reader\n")
    print(
        "| cell | first call | first lap | later laps | each once, with frees | peak RSS | held between calls, `into` | reader |"
    )
    print("|---|" + "--:|" * 7)
    for c in WANT:
        d = g["default", c]
        q = lambda f, d=d: r4.show(r4.ratio(d, "into", f, READER))
        held = lambda a, d=d: r4.st.median(
            r["calls"][-1]["idle_rss_kib"] / 1024 for (_, b), r in d.items() if b == a
        )
        print(f"| {c} | {q(r4.first)} | {q(lambda r: r4.lap(r, 0, 'call_ms'))} | {q(r4.call)} | {q(r4.once_each)}"
              f" | {q(lambda r: r['hwm_kib'])} | {held('into'):.0f} | {held(READER):.0f} |")  # fmt: skip


def main() -> None:
    mode = sys.argv[1]
    rows = [json.loads(x) for x in Path(sys.argv[2]).open()]
    bad = faults(rows, json.loads(Path(sys.argv[3]).read_text()), mode == "judge")
    g = r4.group(rows) if not bad else {}
    if mode == "judge" and not bad:
        have = {(b, c, len({k for k, _ in d})) for (b, c), d in g.items()}
        want = {("default", c, n) for c, n in r4.ROUNDS.items()}
        if have != want:
            bad.append(f"cells or rounds differ from the plan: {sorted(have ^ want)}")
    if bad:
        print("VOID\n" + "\n".join(f"- {b}" for b in bad[:40]))
        sys.exit(1)
    if mode == "smoke":
        print(f"{len(rows)} rows, none void")
        return
    for q, cls, why in classify(g):
        print(f"{q}: {cls}")
        for w in why:
            print(f"- {w}")
    compare(g)
    print("\nMiB for memory.")
    r4.WANT.update(WANT)
    r4.table(g)


if __name__ == "__main__":
    main()
