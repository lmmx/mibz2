#!/usr/bin/env python3
"""Judge bench-front-ranks-i9 by the rule in README.md: `score.py judge RUN_DIR [--rounds N]`.
`machine-code base|ranks DISASSEMBLY` checks a build; `self-test` checks the rule offline.
"""

import argparse
import json
import math
import re
import statistics
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "bench"))
from release_preflight import paired_ratio_ci  # noqa: E402

BUILDS = ("default", "jcc32")
PRIMARY = ("wikidata-x4", "wikidata-distinct")
GUARDS = ("text", "runs", "pattern", "records", "random")
CORPORA = (*PRIMARY, "wikidata", *GUARDS)
GAIN, GUARD, RSS = 0.985, 1.015, 1.02
FRONT = re.compile(r"^[0-9a-f]+ <mibz2::runs::ranks::front(?:::h[0-9a-f]+)?>:$", re.M)


def cells(rows: list, build: str, rounds: int) -> tuple:
    out, bad = {}, []
    bad += [f"{build}: {r.get('arm')} {r.get('corpus')}: {r['err']}" for r in rows if r.get("err")]
    for c in CORPORA:
        sel = [r for r in rows if r.get("corpus") == c and not r.get("err")]
        if len({(r["hash"], r["out"]) for r in sel}) != 1:
            bad.append(f"{build} {c}: no output, or outputs that differ")
            continue
        pair = {}
        for r in sel:
            side = "ranks" if f"{build}-ranks/" in r["arm"] else "base"
            pair.setdefault(r["round"], {})[side] = r
        pairs = [(p["ranks"], p["base"]) for p in pair.values() if len(p) == 2]
        if len(pairs) != rounds:
            bad.append(f"{build} {c}: {len(pairs)} paired rounds, {rounds} asked")
            continue
        ratio, lo, hi = paired_ratio_ci(
            [a["wall"] for a, _ in pairs], [b["wall"] for _, b in pairs]
        )
        med = [statistics.median(p[i]["wall"] for p in pairs) * 1e3 for i in (1, 0)]
        rss = [statistics.median(p[i]["rss_kb"] for p in pairs) for i in (1, 0)]
        out[c] = {
            "base_ms": med[0],
            "ranks_ms": med[1],
            "ratio": ratio,
            "lo": lo,
            "hi": hi,
            "rss": rss[1] / rss[0],
        }
    return out, bad


def judge(rows: dict, rounds: int) -> dict:
    table, bad = {}, []
    for b in BUILDS:
        table[b], more = cells(rows[b], b, rounds)
        bad += more
    if bad:
        return {"verdict": "VOID", "problems": bad, "table": table}
    every = [(b, c, v) for b in BUILDS for c, v in table[b].items()]
    notes = [
        f"{b} {c}: {v['ratio']:.4f}" for b, c, v in every if c in GUARDS and v["ratio"] > GUARD
    ]
    notes += [f"{b} {c}: peak RSS {v['rss']:.3f}" for b, c, v in every if v["rss"] > RSS]
    main = [v for _, c, v in every if c in PRIMARY]
    if all(v["hi"] < GAIN for v in main):
        verdict = "GAIN WITH A GUARD TO SETTLE" if notes else "GAIN"
    elif all(v["hi"] < 1 for v in main):
        verdict = "SMALL GAIN"
    elif any(v["lo"] > 1 for v in main):
        verdict = "SLOWER"
    else:
        verdict = "NOT RESOLVED"
    return {"verdict": verdict, "problems": notes, "table": table}


def show(j: dict) -> str:
    lines = [
        f"front-ranks, decode_parallel, fresh output: {j['verdict']}",
        *(f"- {p}" for p in j["problems"]),
    ]
    lines += [
        "",
        "| build | corpus | base ms | front-ranks ms | ratio [95%] | peak RSS |",
        "|---|---|--:|--:|---|--:|",
    ]
    for b, t in j["table"].items():
        lines += [
            f"| {b} | {c} | {v['base_ms']:.2f} | {v['ranks_ms']:.2f} | {v['ratio']:.4f} [{v['lo']:.4f}, {v['hi']:.4f}] | {v['rss']:.3f} |"
            for c, v in t.items()
        ]
    return "\n".join(lines)


def machine_code(side: str, text: str) -> list:
    found = FRONT.search(text)
    if side == "base":
        return ["the unflagged build has the new front"] if found else []
    if not found:
        return ["the flagged build has no new front"]
    body = text[found.end() :].split("\n\n", 1)[0]
    return [] if "%ymm" in body else ["the new front has no AVX2 instruction"]


def self_test() -> None:
    def rows(scale: dict, rounds: int = 12, rss: int = 100) -> dict:
        return {
            b: [
                {
                    "arm": f"mibz2-whole@/w/{b}-{s}/release/examples/ab",
                    "corpus": c,
                    "round": r,
                    "hash": c,
                    "out": 1,
                    "wall": (0.25 + 0.0002 * math.sin(7 * r + (s == "base")))
                    * (scale.get(c, 1) if s == "ranks" else 1),
                    "rss_kb": rss if s == "ranks" else 100,
                }
                for r in range(rounds)
                for c in CORPORA
                for s in ("base", "ranks")
            ]
            for b in BUILDS
        }

    both = lambda x: dict.fromkeys(PRIMARY, x)  # noqa: E731
    for data, want in [
        (rows(both(0.96)), "GAIN"),
        (rows({**both(0.96), "runs": 1.03}), "GAIN WITH A GUARD TO SETTLE"),
        (rows(both(0.96), rss=103), "GAIN WITH A GUARD TO SETTLE"),
        (rows({**both(0.96), "wikidata-distinct": 0.99}), "SMALL GAIN"),
        (rows({}), "NOT RESOLVED"),
        (rows({"wikidata-x4": 1.02}), "SLOWER"),
        (rows(both(0.96), rounds=11), "VOID"),
    ]:
        got = judge(data, 12)["verdict"]
        assert got == want, (got, want)
    wrong = rows(both(0.96))
    wrong["jcc32"][0]["hash"] = "other"
    assert judge(wrong, 12)["verdict"] == "VOID"
    sym = "0000 <mibz2::runs::ranks::front>:\n  vpaddw %ymm0,%ymm1,%ymm2\n\n"
    assert not machine_code("ranks", sym) and machine_code("base", sym)
    assert not machine_code("base", "") and machine_code("ranks", "")
    assert machine_code("ranks", sym.replace("ymm", "xmm") + "0001 <other>:\n  %ymm0\n")
    with tempfile.TemporaryDirectory() as d:
        for b, v in rows(both(0.96)).items():
            Path(d, f"runs-{b}.jsonl").write_text("\n".join(map(json.dumps, v)))
        assert judge(load(Path(d)), 12)["verdict"] == "GAIN"
    print("score.py: the rule holds on 11 made-up runs")


def load(run: Path) -> dict:
    return {
        b: [json.loads(x) for x in (run / f"runs-{b}.jsonl").read_text().splitlines() if x.strip()]
        for b in BUILDS
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)
    j = sub.add_parser("judge")
    j.add_argument("run", type=Path)
    j.add_argument("--rounds", type=int, default=12)
    m = sub.add_parser("machine-code")
    m.add_argument("side", choices=("base", "ranks"))
    m.add_argument("file", type=Path)
    sub.add_parser("self-test")
    a = ap.parse_args()
    if a.cmd == "self-test":
        self_test()
        return 0
    if a.cmd == "machine-code":
        bad = machine_code(a.side, a.file.read_text())
        print(f"{a.side}: {'; '.join(bad) or 'as registered'}")
        return 1 if bad else 0
    v = judge(load(a.run), a.rounds)
    (a.run / "verdict.json").write_text(json.dumps(v, indent=2) + "\n")
    print(show(v))
    return 2 if v["verdict"] == "VOID" else 0


if __name__ == "__main__":
    sys.exit(main())
