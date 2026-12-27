#!/usr/bin/env python3
"""Judge bench-fallback-crossover-i9 by README.md's rule: `score.py judge RUN_DIR [--rounds N]`.

`grid` prints each `ab run` for run.sh, `self-test` checks the rule offline, `power` simulates it at
the i9's recorded noise.
"""

import argparse
import importlib.util
import json
import math
import random
import re
import statistics
import sys
from pathlib import Path

# the first run's registered outputs, limits and intervals, unchanged
_spec = importlib.util.spec_from_file_location(
    "adopt_score", Path(__file__).resolve().parents[1] / "adopt/score.py"
)
adopt = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(adopt)
interval, OUTPUT, READER, WHOLE = adopt.interval, adopt.OUTPUT, adopt.READER, adopt.WHOLE

# rows of concurrent fallback inversions, in the order they are tried: three full blocks, then four
CROSSOVERS = ("2250000", "3150000")
ALWAYS = "0"
BOTH = ("base", *CROSSOVERS)
PRICED = (*BOTH, ALWAYS)
TWINNED = ("base", "twin", *CROSSOVERS)
UN, SP = "unpinned", "spread"
# (build, placement, decoder, threads, rounds at the asked 12, sides, corpora). Unpinned is every CPU
# allowed; `spread` is one CPU a core
GRID = (
    # the crossover itself. At the counts the first run left out, the reader also always takes the
    # forward table, which prices it
    ("default", UN, READER, (2, 3), 16, PRICED, ("text-x8", "pattern")),
    ("default", UN, READER, (6, 8), 12, PRICED, ("text-x8", "pattern")),
    ("default", UN, WHOLE, (2, 3), 16, BOTH, ("text-x8", "pattern")),
    ("default", UN, WHOLE, (6, 8), 12, BOTH, ("text-x8", "pattern")),
    ("default", UN, READER, (1, 4), 16, BOTH, ("text-x8", "pattern")),
    ("default", UN, WHOLE, (1, 4), 16, BOTH, ("text-x8", "pattern")),
    ("default", UN, READER, (10,), 24, TWINNED, ("text-x8",)),
    ("default", UN, WHOLE, (10,), 24, TWINNED, ("text-x8",)),
    ("default", UN, READER, (10,), 12, BOTH, ("pattern",)),
    ("default", UN, WHOLE, (10,), 12, BOTH, ("pattern",)),
    ("default", UN, READER, (20,), 12, BOTH, ("text-x8", "pattern")),
    ("default", UN, WHOLE, (20,), 12, BOTH, ("text-x8", "pattern")),
    ("default", SP, READER, (1, 4, 10), 12, BOTH, ("text", "pattern")),
    # the guards of the first run
    ("default", UN, WHOLE, (10,), 24, BOTH, ("wikidata-x4",)),
    ("default", UN, READER, (10,), 16, BOTH, ("wikidata-x4",)),
    ("default", SP, READER, (1, 10), 16, BOTH, ("wikidata",)),
    ("default", UN, WHOLE, (10,), 12, BOTH, ("wikidata-distinct",)),
    ("default", SP, READER, (1, 10), 12, BOTH, ("runs", "records", "random")),
    ("default", UN, READER, (10,), 24, BOTH, ("mixed",)),
    ("default", UN, WHOLE, (10,), 24, BOTH, ("mixed",)),
    ("default", UN, READER, (10,), 12, BOTH, ("enwiki",)),
    ("default", UN, WHOLE, (10,), 12, BOTH, ("enwiki",)),
    ("default", SP, READER, (1,), 12, BOTH, ("enwiki",)),
    ("jcc32", UN, WHOLE, (10,), 16, BOTH, ("text-x8", "wikidata-x4")),
    ("jcc32", UN, READER, (10,), 16, BOTH, ("text-x8",)),
    ("jcc32", SP, READER, (1,), 16, BOTH, ("wikidata", "text-x8", "pattern")),
)
CELLS = {
    (b, p, d, t, c): (n, sides) for b, p, d, ts, n, sides, cs in GRID for t in ts for c in cs
}
WIKI = [x for x in CELLS if x[4].startswith("wikidata")]
TEXT = [x for x in CELLS if x[4].startswith("text")]
PATTERN = [x for x in CELLS if x[4] == "pattern"]
SECONDARY = [x for x in CELLS if x[4] in ("runs", "records", "random")]
# reported by itself; its absence or its figure decides nothing
ENWIKI = [x for x in CELLS if x[4] == "enwiki"]
# no loss is allowed in any one of these cells, nor in all of a group together
KEEP = {
    "Wikidata": WIKI,
    "text": TEXT,
    "pattern": PATTERN,
    "text, up to 4 threads": [x for x in TEXT if x[3] <= 4],
    "pattern, up to 4 threads": [x for x in PATTERN if x[3] <= 4],
}
HEAD = [("default", UN, d, 10, "text-x8") for d in (WHOLE, READER)]
STEADY = [x for x in CELLS if x[4] == "mixed"] + [
    ("default", UN, WHOLE, 10, "wikidata-x4"),
    ("default", SP, READER, 1, "wikidata"),
    ("default", SP, READER, 10, "wikidata"),
]
SPEED, MEMORY, GROWTH = adopt.SPEED, adopt.MEMORY, adopt.GROWTH
SECONDARY_LOSS, SAME = adopt.SECONDARY_LOSS, adopt.SAME


def asked(x: tuple, rounds: int) -> int:
    """The cell's paired rounds when the run is asked for `rounds`."""
    return CELLS[x][0] * rounds // 12


def side_of(arm: str) -> str:
    """Which side of a cell an arm is: the base, its copy, or a crossover."""
    label, _, exe = arm.partition("@")
    crossover = label.partition("+crossover-")[2]
    return crossover or next(s for s in ("base", "twin") if f"-{s}/" in exe)


def workers(r: dict) -> int:
    """The decode workers that used CPU, or the calling thread alone."""
    return len(re.findall(r"\bmibz2-\d+=", r.get("thread_cpu") or "")) or 1


def cells(rows: list, rounds: int) -> tuple:
    """Each cell's paired rounds by side, what voids the run, and Wikipedia's missing cells."""
    pairs, bad, missing = {}, [], []
    for build, place, r in rows:
        x = (build, place, re.split("[+@]", r["arm"])[0], r["threads"], r["corpus"])
        side = side_of(r["arm"])
        where = f"{adopt.name(x)}, {side}, round {r['round']}"
        if x not in CELLS or side not in CELLS[x][1]:
            bad.append(f"{where}: not registered")
            continue
        if r.get("err") or r.get("termination") != "success":
            bad.append(f"{where}: {r.get('termination')}, {r.get('err')!r}")
            continue
        if (r.get("out"), r.get("hash")) != OUTPUT[x[4]]:
            bad.append(f"{where}: not the registered output: {r.get('out')} {r.get('hash')}")
            continue
        if not all(
            isinstance(r.get(k), (int, float)) and 0 < r[k] < math.inf
            for k in ("wall", "cpu", "rss_kb")
        ):
            bad.append(f"{where}: no time or no peak memory")
            continue
        sides = pairs.setdefault(x, {}).setdefault(r["round"], {})
        if side in sides:
            bad.append(f"{where}: twice")
        sides[side] = r
    table = {}
    for x, (_, sides) in CELLS.items():
        full = [p for p in pairs.get(x, {}).values() if all(s in p for s in sides)]
        if len(full) != asked(x, rounds):
            void = missing if x in ENWIKI else bad
            void.append(f"{adopt.name(x)}: {len(full)} whole rounds, {asked(x, rounds)} asked")
            continue
        table[x] = {
            s: {
                k: [math.log(p[s][k] / p["base"][k]) for p in full] for k in ("wall", "cpu", "rss_kb")
            }
            for s in sides
            if s != "base"
        }
        table[x]["ms"] = statistics.median(p["base"]["wall"] for p in full) * 1e3
        table[x]["workers"] = statistics.median(workers(p["base"]) for p in full)
    return table, bad, missing


def judge_one(table: dict, k: str) -> dict:
    """README.md's rule for one crossover."""
    ratio = lambda x, q="wall", ways=1: interval(table[x][k][q], ways)  # noqa: E731
    show = lambda x, q="wall", ways=1: (  # noqa: E731
        "{}: {:.4f} [{:.4f}, {:.4f}]".format(adopt.name(x), *ratio(x, q, ways))
    )
    lost, weigh, notes = [], [], []
    for label, group in KEEP.items():
        found = [x for x in group if ratio(x, ways=len(group))[1] > 1]
        lost += [f"{label} loss: {show(x, ways=len(group))}" for x in found]
        notes += [
            f"above 1 alone, not among {len(group)} cells: {show(x)}"
            for x in group
            if x not in found and ratio(x)[1] > 1
        ]
        logs = [table[x][k]["wall"] for x in group]
        m = statistics.mean(map(statistics.mean, logs))
        e = 1.96 * math.sqrt(sum(statistics.variance(v) / len(v) for v in logs)) / len(group)
        line = "{:.4f} [{:.4f}, {:.4f}]".format(*(math.exp(m + s) for s in (0, -e, e)))
        (lost if m - e > 0 else notes).append(f"{label}, all {len(group)} cells: {line}")
    for x in SECONDARY:
        point, lo, _ = ratio(x)
        if lo > 1:
            (lost if point > SECONDARY_LOSS else notes).append(f"secondary loss: {show(x)}")
    for x in STEADY:
        held = ratio(x, "rss_kb")[2] <= GROWTH
        word = "peak memory" if held else "peak memory may grow"
        (notes if held else weigh).append(f"{word}, {show(x, 'rss_kb')}")
    ways = len(HEAD)
    fast = [
        x
        for x in HEAD
        if ratio(x, ways=ways)[0] <= SPEED
        and ratio(x, ways=ways)[2] < 1
        and ratio(x, "cpu", ways)[2] < 1
    ]
    small = [x for x in HEAD if ratio(x, "rss_kb", ways)[2] < MEMORY]
    notes += [f"faster: {show(x, ways=ways)}" for x in fast]
    notes += [f"peak memory: {show(x, 'rss_kb', ways)}" for x in small]
    if lost:
        verdict = "LOSS"
    elif not fast and not small:
        verdict = "NO GAIN"
    else:
        verdict = "WEIGH MEMORY" if weigh else "ACCEPT"
    return {"verdict": verdict, "notes": lost + weigh + notes}


def judge(rows: list, rounds: int) -> dict:
    """The first crossover that passes, or why none does."""
    table, bad, missing = cells(rows, rounds)
    if bad:
        return {"verdict": "VOID", "notes": bad, "table": table, "each": {}}
    notes = [f"enwiki not measured: {m}" for m in missing]
    drift = []
    for x in table:
        if "twin" in table[x]:
            point, lo, hi = interval(table[x]["twin"]["wall"])
            line = f"the base against its copy, {adopt.name(x)}: {point:.4f} [{lo:.4f}, {hi:.4f}]"
            (drift if lo > 1 + SAME or hi < 1 - SAME else notes).append(line)
    each = {k: judge_one(table, k) for k in CROSSOVERS}
    passed = [k for k in CROSSOVERS if each[k]["verdict"] in ("ACCEPT", "WEIGH MEMORY")]
    if drift:
        verdict = "INCONCLUSIVE"
    elif passed:
        verdict = f"{each[passed[0]]['verdict']} {passed[0]}"
    elif any(v["verdict"] == "LOSS" for v in each.values()):
        verdict = "OWNER OR REPAIR"
    else:
        verdict = "NO GAIN"
    return {"verdict": verdict, "notes": drift + notes, "table": table, "each": each}


def report(j: dict) -> str:
    """The verdict, each crossover's reading and the tables, English Wikipedia apart."""
    out = [f"fallback-crossover: {j['verdict']}", *(f"- {n}" for n in j["notes"])]
    for k, v in j["each"].items():
        out += ["", f"From {k} rows: {v['verdict']}", *(f"- {n}" for n in v["notes"])]
    for title, group in (
        ("Every cell but Wikipedia's", [x for x in CELLS if x not in ENWIKI]),
        ("English Wikipedia, a secondary target. It decides nothing above", ENWIKI),
    ):
        head = "".join(f" wall {k} [95%] | RSS |" for k in CROSSOVERS)
        out += ["", f"{title}:", "", f"| cell | workers | base ms |{head} always |"]
        out.append("|---|--:|--:|" + "---|--:|" * len(CROSSOVERS) + "---|")
        for x in group:
            if x not in j["table"]:
                continue
            v = j["table"][x]
            row = f"| {adopt.name(x)} | {v['workers']:g} | {v['ms']:.2f} |"
            for k in CROSSOVERS:
                w, r = interval(v[k]["wall"]), interval(v[k]["rss_kb"])
                row += f" {w[0]:.4f} [{w[1]:.4f}, {w[2]:.4f}] | {r[0]:.3f} |"
            always = v.get(ALWAYS)
            row += " {:.4f} [{:.4f}, {:.4f}] |".format(*interval(always["wall"])) if always else " |"
            out.append(row)
    return "\n".join(out)


def recorded_noise(x: tuple) -> float:
    """The sd of one round's wall log-ratio here, from the first run's bundle."""
    few = x[3] <= 4
    return {
        "text-x8": 0.03 if few else 0.05,
        "text": 0.02 if few else 0.033,
        "pattern": 0.03 if few else 0.076,
        "wikidata-x4": 0.028,
        "wikidata": 0.03,
        "wikidata-distinct": 0.02,
        "random": 0.011,
        "enwiki": 0.03,
    }.get(x[4], 0.05)


def made_up(wall, rss=lambda x, k: 1.0, noise=lambda x: 0.002, seed=1, twin=1.0, rounds=12) -> list:
    """Rows as `ab run` writes them, for true ratios by cell and side."""
    rng = random.Random(seed)
    out = []
    for x, (_, sides) in CELLS.items():
        b, p, d, t, c = x
        for r in range(asked(x, rounds)):
            for s in sides:
                w = 1.0 if s == "base" else twin if s == "twin" else wall(x, s)
                m = 1.0 if s in ("base", "twin") else rss(x, s)
                # (paired noise of sd `noise`: each side gets its share)
                n = math.exp(rng.gauss(0, noise(x) / math.sqrt(2)))
                exe = s if s in ("base", "twin") else "cand"
                label = d if exe == s else f"{d}+crossover-{s}"
                row = {
                    "arm": f"{label}@/w/{b}-{exe}/release/examples/ab",
                    "corpus": c,
                    "threads": t,
                    "round": r,
                    "termination": "success",
                    "err": "",
                    "out": OUTPUT[c][0],
                    "hash": OUTPUT[c][1],
                    "wall": 0.1 * w * n,
                    "cpu": 0.5 * w * n,
                    "rss_kb": 1e5 * m * math.exp(rng.gauss(0, 0.01)),
                    "thread_cpu": "mibz2-0=0.05 mibz2-1=0.04 main=0.01",
                }
                out.append((b, p, row))
    return out


def busy(x: tuple) -> bool:
    """A cell the smaller table is for."""
    return x[4] in ("text", "text-x8", "pattern", "enwiki") and x[3] >= 6


def self_test() -> None:
    """The rule on made-up runs whose right verdict is known."""
    good = lambda x, k: 0.8 if busy(x) else 1.0  # noqa: E731
    lean = lambda x, k: 0.8 if busy(x) else 1.0  # noqa: E731
    flat = lambda x, k: 1.0  # noqa: E731
    first, second = CROSSOVERS

    def but(cond, value, sides=CROSSOVERS, base=good):
        return lambda x, k: value if cond(x) and k in sides else base(x, k)

    at = lambda c, *ts: lambda x: x[4] == c and x[3] in ts  # noqa: E731
    cases = [
        (made_up(good, lean), f"ACCEPT {first}"),
        (made_up(good), f"ACCEPT {first}"),
        (made_up(flat, lean), f"ACCEPT {first}"),
        (made_up(flat), "NO GAIN"),
        # a loss at few workers sends it to the higher crossover, and there to nothing
        (made_up(but(at("pattern", 3), 1.03, (first,)), lean), f"ACCEPT {second}"),
        (made_up(but(at("text-x8", 2), 1.02, (first,)), lean), f"ACCEPT {second}"),
        (made_up(but(at("pattern", 3), 1.03), lean), "OWNER OR REPAIR"),
        (made_up(but(at("text-x8", 1), 1.02), lean), "OWNER OR REPAIR"),
        (made_up(but(at("pattern", 1), 1.02), lean), "OWNER OR REPAIR"),
        # too little to see in any one cell, and gains elsewhere do not hide it
        (made_up(but(lambda x: x[4] == "pattern" and x[3] <= 4, 1.0015), lean), "OWNER OR REPAIR"),
        (made_up(but(lambda x: x in WIKI, 1.002), lean), "OWNER OR REPAIR"),
        (made_up(but(lambda x: x == WIKI[0], 1.01), lean), "OWNER OR REPAIR"),
        (made_up(but(at("random", 10), 1.03), lean), f"ACCEPT {first}"),
        (made_up(but(at("random", 10), 1.07), lean), "OWNER OR REPAIR"),
        (made_up(but(at("enwiki", 10), 1.2), lean), f"ACCEPT {first}"),
        (made_up(good, but(at("mixed", 10), 1.2, base=lean)), f"WEIGH MEMORY {first}"),
        # the arm that always takes the table prices it and decides nothing
        (made_up(but(at("pattern", 2, 3), 1.2, (ALWAYS,)), lean), f"ACCEPT {first}"),
        (made_up(good, lean, twin=1.08), "INCONCLUSIVE"),
        (made_up(good, lean, rounds=11), "VOID"),
    ]
    for i, (rows, want) in enumerate(cases):
        got = judge(rows, 12)
        assert got["verdict"] == want, (i, got["verdict"], want, got["notes"], got["each"])
    whole = cases[0][0]
    assert "decides nothing above" in report(judge(whole, 12))
    verdict = lambda rows: judge(rows, 12)["verdict"]  # noqa: E731
    assert verdict([r for r in whole if r[2]["corpus"] != "enwiki"]) == f"ACCEPT {first}"
    assert verdict([r for r in whole if r[2]["corpus"] != "mixed"]) == "VOID"
    assert verdict([r for r in whole if side_of(r[2]["arm"]) != ALWAYS]) == "VOID"
    assert verdict([*whole, whole[0]]) == "VOID"
    # each edit alone voids it, on any candidate row, Wikipedia's too
    mine = [i for i, r in enumerate(whole) if "+crossover-" in r[2]["arm"]]
    wiki = [i for i in mine if whole[i][2]["corpus"] == "enwiki"]
    edits = [
        {"termination": "signal 11"},
        {"termination": None},
        {"err": "Crc"},
        {"out": 0, "hash": ""},
        {"wall": 0},
        {"cpu": None},
        {"rss_kb": math.nan},
        {"threads": 5},
    ]
    for edit in edits:
        for i in (mine[0], wiki[0]):
            rows = list(whole)
            rows[i] = (*whole[i][:2], whole[i][2] | edit)
            assert verdict(rows) == "VOID", edit
    print(f"score.py: the rule holds on {len(cases) + 4 + 2 * len(edits)} made-up runs of {len(CELLS)} cells")


def power(times: int) -> None:
    """How often the rule says what, for known true effects."""
    first, _ = CROSSOVERS
    good = lambda x, k: 0.8 if busy(x) else 1.0  # noqa: E731
    lean = lambda x, k: 0.8 if busy(x) else 1.0  # noqa: E731

    def low(c, loss, ts, sides=CROSSOVERS):
        return lambda x, k: (
            loss if x[4].startswith(c) and x[3] in ts and k in sides else good(x, k)
        )

    for label, wall, rss in (
        ("no effect at all", lambda x, k: 1.0, lambda x, k: 1.0),
        ("20% faster from 6 threads, level below", good, lean),
        ("the same 8% faster", lambda x, k: 0.92 if busy(x) else 1.0, lean),
        ("and pattern 3% slower at 3 and 4 with the first", low("pattern", 1.03, (3, 4), (first,)), lean),
        ("and pattern 5% slower at 3 and 4 with the first", low("pattern", 1.05, (3, 4), (first,)), lean),
        ("and text 2% slower at 2 to 4 with both", low("text", 1.02, (2, 3, 4)), lean),
        ("and text 1% slower at 1 with both", low("text", 1.01, (1,)), lean),
        ("and text 3% slower at 1 with both", low("text", 1.03, (1,)), lean),
        ("and Wikidata 0.5% slower with both", low("wikidata", 1.005, (1, 10)), lean),
        ("and Wikidata 1% slower with both", low("wikidata", 1.01, (1, 10)), lean),
    ):
        tally: dict = {}
        for seed in range(times):
            v = judge(made_up(wall, rss, recorded_noise, seed), 12)["verdict"]
            tally[v] = tally.get(v, 0) + 1
        print(label, {k: f"{n / times:.0%}" for k, n in sorted(tally.items())}, flush=True)


def main() -> int:
    """The command line."""
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for cmd in ("judge", "grid"):
        p = sub.add_parser(cmd)
        p.add_argument("--rounds", type=int, default=12)
        if cmd == "judge":
            p.add_argument("run", type=Path)
    sub.add_parser("power").add_argument("--times", type=int, default=200)
    sub.add_parser("self-test")
    a = ap.parse_args()
    if a.cmd == "grid":
        for b, p, d, ts, n, sides, cs in GRID:
            print(b, p, d, ",".join(map(str, ts)), n * a.rounds // 12, ",".join(sides), *cs)
        return 0
    if a.cmd == "self-test":
        self_test()
        return 0
    if a.cmd == "power":
        power(a.times)
        return 0
    rows = []
    for f in sorted(a.run.glob("runs-*.jsonl")):
        _, b, p, _ = f.stem.split("-")
        rows += [(b, p, json.loads(x)) for x in f.read_text().splitlines()]
    v = judge(rows, a.rounds)
    print(report(v))
    v["table"] = {adopt.name(x): c for x, c in v["table"].items()}
    (a.run / "verdict.json").write_text(json.dumps(v, indent=2) + "\n")
    return 2 if v["verdict"] == "VOID" else 0


if __name__ == "__main__":
    sys.exit(main())
