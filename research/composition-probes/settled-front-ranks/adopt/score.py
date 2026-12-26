#!/usr/bin/env python3
"""Judge bench-settled-front-ranks-adopt-i9 by README.md's rule: `score.py judge RUN_DIR [--rounds N]`.
`grid` prints each `ab run` for run.sh, `machine-code base|cand DISASSEMBLY` checks a build,
`self-test` checks the rule offline.
"""

import argparse
import json
import math
import random
import re
import statistics
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "bench"))
from primary_tradeoff import assess  # noqa: E402

READER = "mibz2"
SECONDARY = ("runs", "pattern", "records", "random")
SMALL = ("wikidata-b1", "wikidata-b2")
BIG = ("wikidata-x4", "wikidata-distinct")
# (build, placement, decoder, threads, times the asked rounds, corpora). `text` decodes in some 20 ms
# and is noisy from 2 threads, where it falls into two groups of times a fifth apart (README.md)
GRID = (
    ("default", "spread", READER, (1, 2, 3, 4, 6, 8, 10, 12, 16, 20), 1, ("wikidata",)),
    ("default", "spread", READER, (1, 2, 4, 10), 1, BIG),
    ("default", "unpinned", READER, (4, 10), 1, BIG),
    ("default", "spread", READER, (1, 4), 1, (*SMALL, *SECONDARY)),
    ("default", "spread", READER, (2, 10), 1, ("runs",)),
    ("default", "spread", READER, (1,), 1, ("text",)),
    ("default", "spread", READER, (2,), 20, ("text",)),
    ("default", "spread", READER, (4, 10), 6, ("text",)),
    ("jcc32", "spread", READER, (1, 2, 4, 10), 1, ("wikidata",)),
    ("jcc32", "spread", READER, (1, 4), 1, ("runs",)),
    ("jcc32", "spread", READER, (1,), 1, ("text",)),
    ("jcc32", "spread", READER, (4,), 6, ("text",)),
)
TIMES = {(b, p, d, t, c): n for b, p, d, ts, n, cs in GRID for t in ts for c in cs}
CELLS = list(TIMES)
WIKI = [x for x in CELLS if x[4].startswith("wikidata")]
# the public reader's cells on the release-scaling corpus and placement
CONTRACT = [x for x in CELLS if x[:3] == ("default", "spread", READER) and x[4] == "wikidata"]
# the cells of the reader production uses, on its own corpora: only their gains can excuse a cost
SHIPPED = [x for x in CELLS if x[4] in ("wikidata", *BIG)]
# a small loss spread over many cells hides from a test of each: these are also tested as one
POOLS = {
    "x1, 1 to 6 threads": [x for x in CONTRACT if x[3] <= 6],
    "x1, 8 to 20 threads": [x for x in CONTRACT if x[3] >= 8],
    # apart, or the gains expected at 1 to 4 threads would hide a loss at 10
    "x4 and distinct, 1 to 4 threads": [x for x in SHIPPED if x[4] in BIG and x[3] < 10],
    "x4 and distinct, 10 threads": [x for x in SHIPPED if x[4] in BIG and x[3] == 10],
}
LOSS, RSS, RSS_MIB, SUBSTANTIAL = 1.05, 1.10, 64, 0.95
FRONT = re.compile(r"^[0-9a-f]+ <mibz2::runs::ranks::front(?:::h[0-9a-f]+)?>:$", re.M)
ROUTE = re.compile(r"^[0-9a-f]+ <mibz2::queue_ranks[^\n]*>:$", re.M)


def t_quantile(p: float, df: int) -> float:
    """The `p` quantile of Student's t (p > 0.5), by bisection on its integral."""
    c = math.exp(math.lgamma((df + 1) / 2) - math.lgamma(df / 2)) / math.sqrt(df * math.pi)

    def below(x: float) -> float:
        n = 2000
        f = lambda u: c * (1 + u * u / df) ** (-(df + 1) / 2)  # noqa: E731
        s = f(0) + f(x) + sum((4 if i % 2 else 2) * f(i * x / n) for i in range(1, n))
        return 0.5 + s * x / n / 3

    lo, hi = 0.0, 60.0
    for _ in range(60):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if below(mid) < p else (lo, mid)
    return hi


def name(x: tuple) -> str:
    build, place, decoder, threads, corpus = x
    return f"{corpus}, {threads} threads, {place}, {build}"


def cells(rows: dict, rounds: int) -> tuple:
    """Each cell's paired geometric-mean ratio, with its 95% interval and the one that holds for
    every Wikidata cell at once (Bonferroni); and what makes the run void."""
    ones = {n: t_quantile(0.975, rounds * n - 1) for n in set(TIMES.values())}
    all_ = t_quantile(1 - 0.025 / len(WIKI), rounds - 1)
    pairs, seen, bad = {}, {}, []
    for (build, place), rs in rows.items():
        for r in rs:
            decoder, _, exe = r["arm"].partition("@")
            x = (build, place, decoder, r["threads"], r["corpus"])
            if x not in CELLS:
                continue
            if r.get("err"):
                bad.append(f"{name(x)}: {r['err']}")
                continue
            seen.setdefault(r["corpus"], set()).add((r["hash"], r["out"]))
            side = "cand" if f"{build}-cand/" in exe else "base"
            pairs.setdefault(x, {}).setdefault(r["round"], {})[side] = r
    bad += [f"{c}: outputs that differ" for c, h in seen.items() if len(h) != 1]
    out = {}
    for x in CELLS:
        ps = [p for p in pairs.get(x, {}).values() if len(p) == 2]
        asked, one = rounds * TIMES[x], ones[TIMES[x]]
        if len(ps) != asked:
            bad.append(f"{name(x)}: {len(ps)} paired rounds, {asked} asked")
            continue
        logs = [math.log(p["cand"]["wall"] / p["base"]["wall"]) for p in ps]
        m, se = statistics.mean(logs), statistics.stdev(logs) / math.sqrt(asked)
        med = lambda s, k: statistics.median(p[s][k] for p in ps)  # noqa: E731
        out[x] = {
            "logs": logs,
            "base_ms": med("base", "wall") * 1e3,
            "cand_ms": med("cand", "wall") * 1e3,
            "ratio": math.exp(m),
            "lo": math.exp(m - one * se),
            "hi": math.exp(m + one * se),
            "lo_all": math.exp(m - all_ * se),
            "hi_all": math.exp(m + all_ * se),
            "cpu": med("cand", "cpu") / med("base", "cpu"),
            "rss": med("cand", "rss_kb") / med("base", "rss_kb"),
            "rss_mib": (med("cand", "rss_kb") - med("base", "rss_kb")) / 1024,
        }
    return out, bad


def pooled(table: dict, group: list, rounds: int) -> tuple:
    """The cells' geometric-mean ratio, each round one sample, with its 95% interval."""
    means = [statistics.mean(rs) for rs in zip(*(table[x]["logs"] for x in group))]
    m = statistics.mean(means)
    e = t_quantile(0.975, rounds - 1) * statistics.stdev(means) / math.sqrt(rounds)
    return math.exp(m), math.exp(m - e), math.exp(m + e)


def judge(rows: dict, rounds: int) -> dict:
    table, bad = cells(rows, rounds)
    if bad:
        return {"verdict": "VOID", "notes": bad, "table": table}
    say = lambda x: (
        f"{name(x)}: {table[x]['ratio']:.4f} [{table[x]['lo']:.4f}, {table[x]['hi']:.4f}]"
    )  # noqa: E731
    owner, notes = [], []
    for x in WIKI:
        if table[x]["lo_all"] > 1:
            owner.append(f"Wikidata loss: {say(x)}")
        elif table[x]["lo"] > 1:
            notes.append(f"above 1 alone, not among {len(WIKI)} cells: {say(x)}")
    for label, group in POOLS.items():
        m, lo, hi = pooled(table, group, rounds)
        (owner if lo > 1 else notes).append(
            f"{'Wikidata loss, ' if lo > 1 else ''}pooled over {label}: {m:.4f} [{lo:.4f}, {hi:.4f}]"
        )
    # `text` against the policy's envelope, each layout by itself. Wikidata's losses are judged
    # above, so its cells enter with the interval that holds for all of them.
    for build in ("default", "jcc32"):
        status, lines = assess(
            [
                {
                    "corpus": "text" if x[4] == "text" else "wikidata",
                    "threads": f"{x[3]} {x[1]} {x[2]}",
                    "point": v["ratio"],
                    "lo": v["lo"] if x[4] == "text" else min(v["lo_all"], 1),
                    "hi": v["hi"] if x[4] == "text" else v["hi_all"],
                }
                for x, v in table.items()
                if x[0] == build and (x[4] == "text" or x in SHIPPED)
            ]
        )
        (owner if status == "owner" else notes).extend(f"{build}: {s}" for s in lines)
    substantial = any(table[x]["hi_all"] < 1 and table[x]["ratio"] <= SUBSTANTIAL for x in SHIPPED)
    weigh = []
    for x, v in table.items():
        if x[4] in SECONDARY and v["lo"] > 1:
            (owner if v["ratio"] > LOSS else notes).append(f"secondary loss: {say(x)}")
        if v["rss"] > RSS:
            # section 2 rule 4: accepted by rule with a substantial primary gain, else weighed
            fine = substantial and v["rss_mib"] <= RSS_MIB
            (notes if fine else weigh).append(
                f"peak RSS {v['rss']:.3f} (+{v['rss_mib']:.1f} MiB): {name(x)}"
            )
    gains = [x for x in CONTRACT if table[x]["hi_all"] < 1]
    notes += [f"gain on the release-scaling cell: {say(x)}" for x in gains]
    if owner:
        verdict = "OWNER OR REPAIR"
    elif not gains:
        verdict = "NO GAIN"
    else:
        verdict = "WEIGH MEMORY" if weigh else "ACCEPT"
    return {"verdict": verdict, "notes": owner + weigh + notes, "table": table}


def show(j: dict) -> str:
    out = [f"settled-ranks, BzReader: {j['verdict']}", *(f"- {n}" for n in j["notes"]), ""]
    out += [
        "| cell | base ms | candidate ms | wall [95%] | CPU | peak RSS |",
        "|---|--:|--:|---|--:|--:|",
    ]
    out += [
        f"| {name(x)} | {v['base_ms']:.2f} | {v['cand_ms']:.2f} "
        f"| {v['ratio']:.4f} [{v['lo']:.4f}, {v['hi']:.4f}] | {v['cpu']:.3f} | {v['rss']:.3f} |"
        for x, v in j["table"].items()
    ]
    return "\n".join(out)


def machine_code(side: str, text: str) -> list:
    """The front is in both builds (#3940's route has it); its new caller only in the candidate."""
    front = FRONT.search(text)
    bad = []
    if not front or "%ymm" not in text[front.end() :].split("\n\n", 1)[0]:
        bad.append("no AVX2 front")
    if bool(ROUTE.search(text)) != (side == "cand"):
        bad.append("the new route is missing" if side == "cand" else "the base has the new route")
    return bad


def self_test() -> None:
    assert abs(t_quantile(0.975, 11) - 2.20099) < 1e-4
    assert abs(t_quantile(0.975, 9) - 2.26216) < 1e-4

    def rows(scale, rounds: int = 10, rss: float = 100, kb: float = 100) -> dict:
        out = {(b, p): [] for b, p, *_ in CELLS}
        for x in CELLS:
            b, p, d, t, c = x
            for r in range(rounds * TIMES[x]):
                for s in ("base", "cand"):
                    f = scale(x) if s == "cand" else 1
                    out[b, p].append(
                        dict(
                            arm=f"{d}@/w/{b}-{s}/release/examples/ab",
                            corpus=c,
                            threads=t,
                            round=r,
                            hash=c,
                            out=1,
                            wall=(0.25 + 0.0002 * math.sin(7 * r + (s == "base"))) * f,
                            cpu=1,
                            rss_kb=(rss if s == "cand" else 100) * kb,
                        )
                    )
        return out

    few = lambda x: 0.96 if x in WIKI and x[3] <= 4 else 1  # noqa: E731
    but = lambda f, v: lambda x: v if f(x) else few(x)  # noqa: E731
    cases = [
        (rows(few), "ACCEPT"),
        (rows(lambda x: 1), "NO GAIN"),
        # a gain only in small blocks
        (rows(lambda x: 0.9 if x[4] in SMALL else 1), "NO GAIN"),
        (rows(but(lambda x: x == CONTRACT[-1], 1.01)), "OWNER OR REPAIR"),
        (
            rows(but(lambda x: x[0] == "jcc32" and x[4] == "wikidata" and x[3] == 10, 1.02)),
            "OWNER OR REPAIR",
        ),
        (rows(but(lambda x: x[4] == "wikidata-b1", 1.02)), "OWNER OR REPAIR"),
        (rows(but(lambda x: x[4] == "text", 1.01)), "ACCEPT"),
        (rows(but(lambda x: x[4] == "text", 1.04)), "OWNER OR REPAIR"),
        (rows(but(lambda x: x[4] == "runs", 1.04)), "ACCEPT"),
        (rows(but(lambda x: x[4] == "runs", 1.06)), "OWNER OR REPAIR"),
        # a gain only in small blocks excuses nothing
        (
            rows(lambda x: 1.04 if x[4] == "text" else 0.85 if x[4] in SMALL else few(x)),
            "OWNER OR REPAIR",
        ),
        (rows(lambda x: 0.85 if x[4] in SMALL else few(x), rss=116), "WEIGH MEMORY"),
        # memory: over 10% is accepted by rule with a gain of 5% somewhere and at most 64 MiB
        (rows(few, rss=111), "WEIGH MEMORY"),
        (rows(lambda x: 1, rss=111), "NO GAIN"),
        (rows(but(lambda x: x == CONTRACT[1], 0.94), rss=111), "ACCEPT"),
        (rows(but(lambda x: x == CONTRACT[1], 0.94), rss=170, kb=1024), "WEIGH MEMORY"),
        (rows(few, rounds=9), "VOID"),
    ]
    for i, (data, want) in enumerate(cases):
        got = judge(data, 10)
        assert got["verdict"] == want, (i, got["verdict"], want, got["notes"])
    # a 2% loss at the high counts under 2% noise a run, seen in its own pool and no other
    for label in ("x1, 8 to 20 threads", "x4 and distinct, 10 threads"):
        rng = random.Random(1)
        noisy = rows(lambda x, group=POOLS[label]: 1.02 if x in group else few(x))
        for rs in noisy.values():
            for x in rs:
                x["wall"] *= math.exp(rng.gauss(0, 0.02 if x["threads"] >= 8 else 0))
        got = judge(noisy, 10)
        flagged = [n for n in got["notes"] if n.startswith("Wikidata loss, pooled")]
        assert got["verdict"] == "OWNER OR REPAIR"
        assert [label in n for n in flagged] == [True], flagged
    short = rows(few)
    drop = next(
        r for r in short["default", "spread"] if (r["corpus"], r["threads"]) == ("text", 2)
    )
    short["default", "spread"].remove(drop)
    assert judge(short, 10)["verdict"] == "VOID"
    wrong = rows(few)
    wrong["default", "spread"][0]["hash"] = "other"
    assert judge(wrong, 10)["verdict"] == "VOID"
    print(f"score.py: the rule holds on {len(cases) + 2} made-up runs of {len(CELLS)} cells")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)
    j = sub.add_parser("judge")
    j.add_argument("run", type=Path)
    j.add_argument("--rounds", type=int, default=10)
    m = sub.add_parser("machine-code")
    m.add_argument("side", choices=("base", "cand"))
    m.add_argument("file", type=Path)
    sub.add_parser("grid")
    sub.add_parser("self-test")
    a = ap.parse_args()
    if a.cmd == "grid":
        for b, p, d, ts, n, cs in GRID:
            print(b, p, d, ",".join(map(str, ts)), n, *cs)
        return 0
    if a.cmd == "self-test":
        self_test()
        return 0
    if a.cmd == "machine-code":
        bad = machine_code(a.side, a.file.read_text())
        print(f"{a.side}: {'; '.join(bad) or 'as registered'}")
        return 1 if bad else 0
    rows = {}
    for b, p in {x[:2] for x in CELLS}:
        files = sorted(a.run.glob(f"runs-{b}-{p}-*.jsonl"))
        rows[b, p] = [json.loads(x) for f in files for x in f.read_text().splitlines()]
    v = judge(rows, a.rounds)
    print(show(v))
    v["table"] = {name(x): c for x, c in v["table"].items()}
    (a.run / "verdict.json").write_text(json.dumps(v, indent=2) + "\n")
    return 2 if v["verdict"] == "VOID" else 0


if __name__ == "__main__":
    sys.exit(main())
