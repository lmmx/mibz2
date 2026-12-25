#!/usr/bin/env python3
"""Judge bench-front-ranks-adopt-i9 by README.md's rule: `score.py judge RUN_DIR [--rounds N]`.
`base-features` prints the base arm's features, `machine-code base|ranks DISASSEMBLY` checks a
build, `self-test` checks the rule offline.
"""

import argparse
import importlib.util
import json
import math
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "bench"))
from primary_tradeoff import assess  # noqa: E402

# the first run's reading of pairs, and its check of the machine code
spec = importlib.util.spec_from_file_location("first_run", HERE.parent / "i9" / "score.py")
first = importlib.util.module_from_spec(spec)
spec.loader.exec_module(first)

WIKIDATA = ("wikidata-x4", "wikidata-x8", "wikidata-distinct", "wikidata")
# recompressed in small blocks: a loss here refuses, a gain here excuses nothing
SMALL_BLOCKS = ("wikidata-b1", "wikidata-b2", "wikidata-b4")
SECONDARY = ("runs", "pattern", "records", "random")
ALL = (*WIKIDATA, *SMALL_BLOCKS, "text", *SECONDARY)
GRID = {
    ("default", 10): ALL,
    ("jcc32", 10): ALL,
    ("default", 20): ("wikidata-x4", "wikidata-distinct", "text"),
}
SMALL, RSS = 1.015, 1.10
# no block of these is taken into the front (README): in the aligned layout they are only noted
NEVER_IN = ("pattern", "records", "random")


def base_features() -> str:
    f = tomllib.loads((ROOT / "Cargo.toml").read_text())["features"]
    assert "front-ranks" in f["default"] and "program-ranks" not in f["default"]
    return ",".join(x for x in f["default"] if x != "front-ranks")


def judge(rows: dict, rounds: int) -> dict:
    table, bad = {}, []
    for (build, threads), corpora in GRID.items():
        first.CORPORA = corpora
        t, more = first.cells(rows[build, threads], build, rounds)
        table[f"{build} {threads}"] = t
        bad += [f"{threads} threads, {m}" for m in more]
    if bad:
        return {"verdict": "VOID", "notes": bad, "table": table}
    each = [(k, c, v) for k, t in table.items() for c, v in t.items()]
    name = lambda k, c, v: f"{k} {c}: {v['ratio']:.4f} [{v['lo']:.4f}, {v['hi']:.4f}]"  # noqa: E731
    owner, notes = [], []
    # the primary corpora by the policy's own envelope, each layout by itself
    for layout in ("default", "jcc32"):
        status, lines = assess(
            [
                {
                    "corpus": "text" if c == "text" else "wikidata",
                    "threads": k,
                    "point": v["ratio"],
                    "lo": v["lo"],
                    "hi": v["hi"],
                }
                for k, c, v in each
                if k.startswith(layout) and (c == "text" or c in WIKIDATA)
            ]
        )
        (owner if status == "owner" else notes).extend(f"{layout}: {x}" for x in lines)
    for k, c, v in each:
        if c in SMALL_BLOCKS and v["lo"] > 1:
            owner.append(f"small-block Wikidata loss: {name(k, c, v)}")
        if c not in SECONDARY or v["lo"] <= 1:
            continue
        if k == "jcc32 10" and c in NEVER_IN:
            if v["ratio"] > SMALL:
                notes.append(f"does not decide, the front takes none of it: {name(k, c, v)}")
        elif v["ratio"] > SMALL:
            owner.append(f"secondary loss over {SMALL}: {name(k, c, v)}")
        else:
            notes.append(f"secondary loss inside the envelope: {name(k, c, v)}")
    owner += [f"{k} {c}: peak RSS {v['rss']:.3f}" for k, c, v in each if v["rss"] > RSS]
    main = ("wikidata-x4", "wikidata-distinct")
    notes += [
        f"not resolved in the aligned layout: {name('jcc32 10', c, table['jcc32 10'][c])}"
        for c in main
        if table["jcc32 10"][c]["hi"] >= 1
    ]
    if owner:
        verdict, notes = "OWNER OR REPAIR", owner + notes
    else:
        verdict = "ACCEPT" if all(table["default 10"][c]["hi"] < 1 for c in main) else "NO GAIN"
    return {"verdict": verdict, "notes": notes, "table": table}


def show(j: dict) -> str:
    out = [f"front-ranks as a default, decode_parallel, fresh output: {j['verdict']}"]
    out += [f"- {n}" for n in j["notes"]]
    out += ["", "| build, threads | corpus | base ms | candidate ms | ratio [95%] | peak RSS |"]
    out += ["|---|---|--:|--:|---|--:|"]
    out += [
        f"| {k} | {c} | {v['base_ms']:.2f} | {v['ranks_ms']:.2f} "
        f"| {v['ratio']:.4f} [{v['lo']:.4f}, {v['hi']:.4f}] | {v['rss']:.3f} |"
        for k, t in j["table"].items()
        for c, v in t.items()
    ]
    return "\n".join(out)


def self_test() -> None:
    def rows(scale: dict, rounds: int = 12, rss: int = 100) -> dict:
        def one(b, n, c, r, s):
            x = scale.get((b, n, c), scale.get(c, 1)) if s == "ranks" else 1
            wall = (0.25 + 0.0002 * math.sin(7 * r + (s == "base"))) * x
            arm = f"mibz2-whole@/w/{b}-{s}/release/examples/ab"
            kb = rss if s == "ranks" else 100
            return dict(arm=arm, corpus=c, round=r, hash=c, out=1, wall=wall, rss_kb=kb)

        sides = ("base", "ranks")
        return {
            (b, n): [one(b, n, c, r, s) for r in range(rounds) for c in cs for s in sides]
            for (b, n), cs in GRID.items()
        }

    wiki = dict.fromkeys((*WIKIDATA, *SMALL_BLOCKS), 0.96)
    # a `text` loss of 4% needs a Wikidata gain of 12%: from x4, not from small blocks
    text = {**wiki, "text": 1.04}
    cases = [
        (rows(wiki), "ACCEPT"),
        (rows({**wiki, "random": 1.012, "text": 1.01}), "ACCEPT"),
        (rows({**wiki, "random": 1.02}), "OWNER OR REPAIR"),
        (rows({**wiki, ("jcc32", 10, "random"): 1.08}), "ACCEPT"),
        (rows({**wiki, ("jcc32", 10, "runs"): 1.02}), "OWNER OR REPAIR"),
        (rows({**wiki, ("jcc32", 10, "text"): 1.10}), "OWNER OR REPAIR"),
        (rows({**wiki, "wikidata-b2": 1.01}), "OWNER OR REPAIR"),
        (rows({**wiki, ("jcc32", 10, "wikidata-b1"): 1.01}), "OWNER OR REPAIR"),
        (rows({**text, "wikidata-b1": 0.70, "wikidata-b2": 0.70}), "OWNER OR REPAIR"),
        (rows({**text, "wikidata-x4": 0.85}), "ACCEPT"),
        (rows({**wiki, "text": 1.03}), "OWNER OR REPAIR"),
        (rows({**wiki, "wikidata": 1.01}), "OWNER OR REPAIR"),
        (rows({**wiki, ("jcc32", 10, "wikidata-x8"): 1.01}), "OWNER OR REPAIR"),
        (rows({**wiki, ("default", 20, "wikidata-x4"): 1.01}), "OWNER OR REPAIR"),
        (rows({**wiki, "wikidata-distinct": 1.0}), "NO GAIN"),
        (rows({**wiki, ("jcc32", 10, "wikidata-x4"): 1.0}), "ACCEPT"),
        (rows(wiki, rss=111), "OWNER OR REPAIR"),
        (rows(wiki, rounds=11), "VOID"),
    ]
    for data, want in cases:
        got = judge(data, 12)["verdict"]
        assert got == want, (got, want)
    for c in NEVER_IN:
        said = judge(rows({**wiki, ("jcc32", 10, c): 1.08}), 12)["notes"]
        assert len(said) == 1 and c in said[0], said
    wrong = rows(wiki)
    wrong["default", 20][0]["hash"] = "other"
    assert judge(wrong, 12)["verdict"] == "VOID"
    print(f"score.py: the rule holds on {len(cases) + 1} made-up runs")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)
    j = sub.add_parser("judge")
    j.add_argument("run", type=Path)
    j.add_argument("--rounds", type=int, default=12)
    m = sub.add_parser("machine-code")
    m.add_argument("side", choices=("base", "ranks"))
    m.add_argument("file", type=Path)
    sub.add_parser("base-features")
    sub.add_parser("self-test")
    a = ap.parse_args()
    if a.cmd == "base-features":
        print(base_features())
        return 0
    if a.cmd == "self-test":
        self_test()
        return 0
    if a.cmd == "machine-code":
        bad = first.machine_code(a.side, a.file.read_text())
        print(f"{a.side}: {'; '.join(bad) or 'as registered'}")
        return 1 if bad else 0
    rows = {
        (b, n): [json.loads(x) for x in (a.run / f"runs-{b}-{n}.jsonl").read_text().splitlines()]
        for b, n in GRID
    }
    v = judge(rows, a.rounds)
    (a.run / "verdict.json").write_text(json.dumps(v, indent=2) + "\n")
    print(show(v))
    return 2 if v["verdict"] == "VOID" else 0


if __name__ == "__main__":
    sys.exit(main())
