#!/usr/bin/env python3
"""Judge bench-forward-fallback-adopt-i9 by README.md's rule: `score.py judge RUN_DIR [--rounds N]`.

`grid` prints each `ab run` for run.sh, `machine-code base|cand DISASSEMBLY` checks a build,
`self-test` checks the rule offline, `power` simulates it at the i9's recorded noise.
"""

import argparse
import json
import math
import random
import re
import statistics
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "bench"))
from primary_tradeoff import assess  # noqa: E402

READER, WHOLE = "mibz2", "mibz2-whole"
# (build, placement, decoder, threads, rounds at the asked 12, whether base also runs as a copy of
# itself, corpora). Unpinned is every CPU allowed; `spread` is one CPU a core
GRID = (
    ("default", "unpinned", WHOLE, (10,), 24, True, ("text-x8", "wikidata-x4")),
    ("default", "unpinned", READER, (10,), 24, True, ("text-x8",)),
    ("default", "unpinned", WHOLE, (4, 20), 12, False, ("text-x8",)),
    ("default", "unpinned", READER, (4, 20), 12, False, ("text-x8",)),
    ("default", "spread", READER, (1,), 12, False, ("text-x8", "text")),
    ("default", "spread", READER, (4, 10), 36, False, ("text",)),
    ("default", "unpinned", READER, (10,), 16, False, ("wikidata-x4",)),
    ("default", "spread", READER, (1, 10), 16, False, ("wikidata",)),
    ("default", "unpinned", WHOLE, (10,), 12, False, ("wikidata-distinct",)),
    ("default", "spread", READER, (1, 10), 12, False, ("runs", "pattern", "records", "random")),
    ("default", "unpinned", READER, (10,), 24, False, ("mixed",)),
    ("default", "unpinned", WHOLE, (10,), 24, False, ("mixed",)),
    ("default", "unpinned", READER, (10,), 12, False, ("enwiki",)),
    ("default", "unpinned", WHOLE, (10,), 12, False, ("enwiki",)),
    ("default", "spread", READER, (1,), 12, False, ("enwiki",)),
    ("jcc32", "unpinned", WHOLE, (10,), 16, False, ("text-x8", "wikidata-x4")),
    ("jcc32", "unpinned", READER, (10,), 16, False, ("text-x8",)),
    ("jcc32", "spread", READER, (1,), 12, False, ("wikidata", "text-x8")),
)
ROUNDS = {(b, p, d, t, c): n for b, p, d, ts, n, _, cs in GRID for t in ts for c in cs}
CELLS = list(ROUNDS)
TWINS = [(b, p, d, t, c) for b, p, d, ts, _, aa, cs in GRID if aa for t in ts for c in cs]
WIKI = [x for x in CELLS if x[4].startswith("wikidata")]
TEXT = [x for x in CELLS if x[4].startswith("text")]
SECONDARY = [x for x in CELLS if x[4] in ("runs", "pattern", "records", "random")]
# reported by itself; its absence or its figure decides nothing
ENWIKI = [x for x in CELLS if x[4] == "enwiki"]
# each corpus's decoded bytes and `ab`'s hash of them, from libbzip2
OUTPUT = {
    "text-x8": (63_501_400, "826eacf18008d332"),
    "text": (31_750_742, "c8d9d8f488b2bffb"),
    "wikidata-x4": (838_800_784, "0bb184f44d120804"),
    "wikidata": (209_700_196, "a8830caee5c511a6"),
    "wikidata-distinct": (2_671_200_000, "24a6c9c48c2a3a55"),
    "mixed": (51_197_088, "51522a642c9541a0"),
    "enwiki": (95_400_000, "c1f6cf992a1e36df"),
    "runs": (20_000_375, "3e251ff22aa916f1"),
    "pattern": (39_200_000, "7a63ce698ad422c9"),
    "records": (19_200_000, "56ff3a0b8c177055"),
    "random": (16_000_000, "2c6bb0107456bc7c"),
}
# where a gain can carry the change: ten unrestricted threads on the text guard, each public API
HEAD = [("default", "unpinned", d, 10, "text-x8") for d in (WHOLE, READER)]
# peak memory must not grow here. (The x4 reader's varies by 8% from run to run: reported only)
STEADY = [x for x in CELLS if x[4] == "mixed"] + [
    ("default", "unpinned", WHOLE, 10, "wikidata-x4"),
    ("default", "spread", READER, 1, "wikidata"),
    ("default", "spread", READER, 10, "wikidata"),
]
SPEED, MEMORY, GROWTH, SECONDARY_LOSS, SAME = 0.95, 0.90, 1.05, 1.05, 0.05
# (however this objdump writes a method's name, or if it leaves it mangled)
WALK = re.compile(r"^[0-9a-f]+ <[^\n]*bwt[^\n]*forward[^\n]*Forward[^\n]*walk[^\n]*>:$", re.M)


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


QUANTILES: dict = {}


def interval(logs: list, ways: int = 1) -> tuple:
    """Geometric mean of the ratios with the 95% interval that holds for `ways` cells at once."""
    n = len(logs)
    if (n, ways) not in QUANTILES:
        QUANTILES[n, ways] = t_quantile(1 - 0.025 / ways, n - 1)
    m = statistics.mean(logs)
    e = QUANTILES[n, ways] * statistics.stdev(logs) / math.sqrt(n)
    return math.exp(m), math.exp(m - e), math.exp(m + e)


def asked(x: tuple, rounds: int) -> int:
    """The cell's paired rounds when the run is asked for `rounds`."""
    return ROUNDS[x] * rounds // 12


def name(x: tuple) -> str:
    """The cell in words."""
    build, place, decoder, threads, corpus = x
    api = {READER: "BzReader", WHOLE: "decode_parallel"}[decoder]
    return f"{corpus}, {api}, {threads} threads, {place}, {build}"


def cells(rows: list, rounds: int) -> tuple:
    """Each cell's log-ratios to the base by quantity, the copies' too, and what voids the run."""
    pairs, bad, missing = {}, [], []
    for build, place, r in rows:
        decoder, _, exe = r["arm"].partition("@")
        x = (build, place, decoder, r["threads"], r["corpus"])
        if x not in ROUNDS:
            continue
        side = next(s for s in ("base", "twin", "cand") if f"{build}-{s}/" in exe)
        where = f"{name(x)}, {side}, round {r['round']}"
        # (a child can print its record and then die: `err` is empty and `termination` says so)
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
    for x in CELLS:
        sides = ("base", "cand", "twin") if x in TWINS else ("base", "cand")
        full = [p for p in pairs.get(x, {}).values() if all(s in p for s in sides)]
        if len(full) != asked(x, rounds):
            void = missing if x in ENWIKI else bad
            void.append(f"{name(x)}: {len(full)} whole rounds, {asked(x, rounds)} asked")
            continue
        logs = lambda s, k: [math.log(p[s][k] / p["base"][k]) for p in full]  # noqa: E731
        table[x] = {
            "wall": logs("cand", "wall"),
            "cpu": logs("cand", "cpu"),
            "rss": logs("cand", "rss_kb"),
            "ms": [statistics.median(p[s]["wall"] for p in full) * 1e3 for s in ("base", "cand")],
        }
        if x in TWINS:
            table[x]["twin"] = logs("twin", "wall")
    return table, bad, missing


def judge(rows: list, rounds: int) -> dict:
    """The verdict by README.md's rule, with what it rests on."""
    table, bad, missing = cells(rows, rounds)
    if bad:
        return {"verdict": "VOID", "notes": bad, "table": table}
    show = lambda x, k="wall", ways=1: (  # noqa: E731
        "{}: {:.4f} [{:.4f}, {:.4f}]".format(name(x), *interval(table[x][k], ways))
    )
    owner, notes, weigh = [], [], []
    drift = []
    for x in TWINS:
        _, lo, hi = interval(table[x]["twin"])
        (drift if lo > 1 + SAME or hi < 1 - SAME else notes).append(
            f"the base against its copy, {show(x, 'twin')}"
        )
    lost = {}
    for label, group in (("Wikidata", WIKI), ("text", TEXT)):
        found = [x for x in group if interval(table[x]["wall"], len(group))[1] > 1]
        lost[label] = [f"{label} loss: {show(x, ways=len(group))}" for x in found]
        notes += [
            f"above 1 alone, not among {len(group)} cells: {show(x)}"
            for x in group
            if x not in found and interval(table[x]["wall"])[1] > 1
        ]
        # a small loss in every cell hides from a test of each
        m = statistics.mean(statistics.mean(table[x]["wall"]) for x in group)
        v = sum(statistics.variance(table[x]["wall"]) / len(table[x]["wall"]) for x in group)
        e = 1.96 * math.sqrt(v) / len(group)
        every = "{:.4f} [{:.4f}, {:.4f}]".format(*(math.exp(m + s) for s in (0, -e, e)))
        (lost[label] if m - e > 0 else notes).append(f"{label}, all {len(group)} cells: {every}")
    owner += lost["Wikidata"]
    if lost["text"]:
        # the policy's envelope for a text loss, which only a Wikidata gain opens
        cell = lambda x, ways: dict(  # noqa: E731
            zip(("point", "lo", "hi"), interval(table[x]["wall"], ways)), threads=f"({name(x)}) "
        )
        status, lines = assess(
            [{"corpus": "text", **cell(x, len(TEXT))} for x in TEXT]
            + [{"corpus": "wikidata", **cell(x, len(WIKI))} for x in WIKI]
        )
        (notes if status == "delegated" else owner).extend(lost["text"] + lines)
    for x in SECONDARY:
        point, lo, _ = interval(table[x]["wall"])
        if lo > 1:
            (owner if point > SECONDARY_LOSS else notes).append(f"secondary loss: {show(x)}")
    for x in STEADY:
        held = interval(table[x]["rss"])[2] <= GROWTH
        (notes if held else weigh).append(
            f"peak memory{'' if held else ' may grow'}, {show(x, 'rss')}"
        )
    fast = [
        x
        for x in HEAD
        if interval(table[x]["wall"], len(HEAD))[0] <= SPEED
        and interval(table[x]["wall"], len(HEAD))[2] < 1
        and interval(table[x]["cpu"], len(HEAD))[2] < 1
    ]
    small = [x for x in HEAD if interval(table[x]["rss"], len(HEAD))[2] < MEMORY]
    notes += [f"faster: {show(x, ways=len(HEAD))}" for x in fast]
    notes += [f"peak memory: {show(x, 'rss', len(HEAD))}" for x in small]
    if drift:
        verdict = "INCONCLUSIVE"
    elif owner:
        verdict = "OWNER OR REPAIR"
    elif not fast and not small:
        verdict = "NO GAIN"
    else:
        verdict = "WEIGH MEMORY" if weigh else "ACCEPT"
    notes += [f"enwiki not measured: {m}" for m in missing]
    return {"verdict": verdict, "notes": drift + owner + weigh + notes, "table": table}


def report(j: dict) -> str:
    """The verdict and its tables, English Wikipedia apart."""
    out = [f"forward-fallback: {j['verdict']}", *(f"- {n}" for n in j["notes"])]
    head = ["", "| cell | base ms | candidate ms | wall [95%] | CPU | peak RSS [95%] |"]
    head.append("|---|--:|--:|---|--:|---|")
    for title, group in (("", [x for x in CELLS if x not in ENWIKI]), ("enwiki", ENWIKI)):
        if title:
            out += ["", "English Wikipedia, a secondary target. It decides nothing above."]
        out += head
        for x in group:
            if x in j["table"]:
                v = j["table"][x]
                w, r = interval(v["wall"]), interval(v["rss"])
                out.append(
                    f"| {name(x)} | {v['ms'][0]:.2f} | {v['ms'][1]:.2f} "
                    f"| {w[0]:.4f} [{w[1]:.4f}, {w[2]:.4f}] | {interval(v['cpu'])[0]:.3f} "
                    f"| {r[0]:.3f} [{r[1]:.3f}, {r[2]:.3f}] |"
                )
    return "\n".join(out)


def machine_code(side: str, text: str) -> list:
    """What is wrong with a build's disassembly: only the candidate has the forward walk."""
    if bool(WALK.search(text)) != (side == "cand"):
        return [
            "the forward walk is missing" if side == "cand" else "the base has the forward walk"
        ]
    return []


def made_up(wall, rss=lambda x: 1.0, noise=lambda x, k: 0.002, rounds=12, seed=1, twin=1.0) -> list:
    """Rows as `ab run` writes them, for true ratios `wall` and `rss` and log-normal `noise`."""
    rng = random.Random(seed)
    out = []
    for x in CELLS:
        b, p, d, t, c = x
        for r in range(asked(x, rounds)):
            for s in ("base", "cand", "twin") if x in TWINS else ("base", "cand"):
                w = {"cand": wall(x), "twin": twin}.get(s, 1.0)
                # (paired noise of sd `noise`: each side gets its share)
                n = lambda k: math.exp(rng.gauss(0, noise(x, k) / math.sqrt(2)))  # noqa: E731
                out.append(
                    (
                        b,
                        p,
                        {
                            "arm": f"{d}@/w/{b}-{s}/release/examples/ab",
                            "corpus": c,
                            "threads": t,
                            "round": r,
                            "termination": "success",
                            "err": "",
                            "hash": OUTPUT[c][1],
                            "out": OUTPUT[c][0],
                            "wall": 0.1 * w * n("wall"),
                            "cpu": 0.5 * w * n("wall"),
                            "rss_kb": 1e5 * (rss(x) if s == "cand" else 1) * n("rss"),
                        },
                    )
                )
    return out


def self_test() -> None:
    """The rule on made-up runs whose right verdict is known."""
    assert abs(t_quantile(0.975, 11) - 2.20099) < 1e-4
    flat = lambda x: 1.0  # noqa: E731
    text = lambda x: 0.88 if x in TEXT else 1.0  # noqa: E731
    lean = lambda x: 0.8 if x in TEXT else 1.0  # noqa: E731
    but = lambda f, v, g=text: lambda x: v if f(x) else g(x)  # noqa: E731
    on = lambda c: lambda x: x[4] == c  # noqa: E731
    cases = [
        (made_up(text, lean), "ACCEPT"),
        (made_up(text), "ACCEPT"),
        # memory alone is enough, with no primary loss
        (made_up(flat, lean), "ACCEPT"),
        (made_up(flat), "NO GAIN"),
        (made_up(lambda x: 0.97 if x in TEXT else 1.0), "NO GAIN"),
        (made_up(lambda x: 0.7 if x in ENWIKI else 1.0), "NO GAIN"),
        (made_up(but(on("enwiki"), 1.2), lean), "ACCEPT"),
        (made_up(but(lambda x: x == WIKI[0], 1.01), lean), "OWNER OR REPAIR"),
        (made_up(but(lambda x: x in WIKI, 1.002), lean, seed=3), "OWNER OR REPAIR"),
        (made_up(but(lambda x: x[4] == "text" and x[3] == 1, 1.02), lean), "OWNER OR REPAIR"),
        # too little in any one text cell to see, and in all of them
        (made_up(lambda x: 1.002 if x in TEXT else 1.0, lean, seed=2), "OWNER OR REPAIR"),
        (made_up(but(on("random"), 1.03), lean), "ACCEPT"),
        (made_up(but(on("random"), 1.07), lean), "OWNER OR REPAIR"),
        (made_up(text, but(on("mixed"), 1.3, lean)), "WEIGH MEMORY"),
        (made_up(text, but(on("wikidata"), 1.08, lean)), "WEIGH MEMORY"),
        (made_up(flat, but(on("mixed"), 1.3, flat)), "NO GAIN"),
        (made_up(text, lean, twin=1.08), "INCONCLUSIVE"),
        (made_up(text, lean, rounds=11), "VOID"),
    ]
    for i, (rows, want) in enumerate(cases):
        got = judge(rows, 12)
        assert got["verdict"] == want, (i, got["verdict"], want, got["notes"])
    whole = made_up(text, lean)
    gone = [r for r in whole if r[2]["corpus"] != "enwiki"]
    assert judge(gone, 12)["verdict"] == "ACCEPT"
    gone = [r for r in whole if r[2]["corpus"] != "mixed"]
    assert judge(gone, 12)["verdict"] == "VOID"
    # each edit alone voids it, on the candidate's rows, all of them or one, Wikipedia's too
    edits = [
        {"termination": "signal 11"},
        {"termination": None},
        {"err": "Crc"},
        {"hash": "other"},
        {"out": 0, "hash": ""},
        {"wall": 0},
        {"cpu": None},
        {"rss_kb": math.nan},
    ]
    mine = [i for i, r in enumerate(whole) if "-cand/" in r[2]["arm"]]
    wiki = [i for i in mine if whole[i][2]["corpus"] == "enwiki"]
    for edit in edits:
        for some in (mine, mine[:1], wiki[:1]):
            rows = list(whole)
            for i in some:
                rows[i] = (*whole[i][:2], whole[i][2] | edit)
            assert judge(rows, 12)["verdict"] == "VOID", edit
    empty = [(b, p, r | {"out": 0, "hash": ""}) for b, p, r in whole]
    assert judge(empty, 12)["verdict"] == "VOID"
    assert judge([*whole, whole[0]], 12)["verdict"] == "VOID"
    assert machine_code("base", "0 <main>:\n") == [] and machine_code("cand", "0 <main>:\n")
    for walk in (
        "<mibz2::bwt::forward::Forward>::walk",
        "_RNvMNtNt5mibz23bwt7forwardNtB2_7Forward4walk",
    ):
        assert machine_code("cand", f"0a <{walk}>:\n") == [] and machine_code(
            "base", f"0a <{walk}>:\n"
        )
    print(
        f"score.py: the rule holds on {len(cases) + 4 + 3 * len(edits)} made-up runs of {len(CELLS)} cells"
    )


def recorded_noise(x: tuple, k: str) -> float:
    """The sd of one round's log-ratio on this i9, from the bundles README.md names."""
    _, _, d, t, c = x
    if k == "rss":
        return {"wikidata-x4": 0.08 if d == READER else 0.01}.get(c, 0.03)
    if c == "text-x8":
        return 0.026 if t == 1 else 0.055
    if c == "text":
        return 0.026 if t == 1 else 0.041
    if c.startswith("wikidata"):
        return 0.012 if c == "wikidata" else 0.021
    return 0.03


def power(times: int) -> None:
    """How often the rule says what, for known true effects."""
    for label, w, r in (
        ("no effect at all", 1.0, 1.0),
        ("text 3% faster, a fifth less memory", 0.97, 0.8),
        ("text 5% faster, memory level", 0.95, 1.0),
        ("text 8% faster, memory level", 0.92, 1.0),
        ("text 12% faster, a fifth less memory", 0.88, 0.8),
        ("text 1% slower, a fifth less memory", 1.01, 0.8),
        ("text 3% slower, a fifth less memory", 1.03, 0.8),
    ):
        tally: dict = {}
        for seed in range(times):
            rows = made_up(
                lambda x: w if x in TEXT else 1.0,
                lambda x: r if x in TEXT else 1.0,
                recorded_noise,
                seed=seed,
            )
            v = judge(rows, 12)["verdict"]
            tally[v] = tally.get(v, 0) + 1
        print(label, {k: f"{n / times:.0%}" for k, n in sorted(tally.items())}, flush=True)
    for loss in (1.005, 1.01, 1.02):
        for where, group in (("every Wikidata cell", WIKI), (name(WIKI[0]), WIKI[:1])):
            hits = sum(
                any(
                    n.startswith("Wikidata loss") or (n.startswith("Wikidata, all") and "[1." in n)
                    for n in judge(
                        made_up(
                            lambda x: loss if x in group else 1.0, noise=recorded_noise, seed=s
                        ),
                        12,
                    )["notes"]
                )
                for s in range(times)
            )
            print(f"a loss of {loss - 1:.1%} in {where}: caught {hits / times:.0%}", flush=True)


def main() -> int:
    """The command line."""
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)
    j = sub.add_parser("judge")
    j.add_argument("run", type=Path)
    j.add_argument("--rounds", type=int, default=12)
    m = sub.add_parser("machine-code")
    m.add_argument("side", choices=("base", "cand"))
    m.add_argument("file", type=Path)
    p = sub.add_parser("power")
    p.add_argument("--times", type=int, default=200)
    g = sub.add_parser("grid")
    g.add_argument("--rounds", type=int, default=12)
    sub.add_parser("self-test")
    a = ap.parse_args()
    if a.cmd == "grid":
        for b, pl, d, ts, n, aa, cs in GRID:
            print(b, pl, d, ",".join(map(str, ts)), n * a.rounds // 12, int(aa), *cs)
        return 0
    if a.cmd == "self-test":
        self_test()
        return 0
    if a.cmd == "power":
        power(a.times)
        return 0
    if a.cmd == "machine-code":
        bad = machine_code(a.side, a.file.read_text())
        print(f"{a.side}: {'; '.join(bad) or 'as registered'}")
        return 1 if bad else 0
    rows = []
    for f in sorted(a.run.glob("runs-*.jsonl")):
        _, b, pl, _ = f.stem.split("-")
        rows += [(b, pl, json.loads(x)) for x in f.read_text().splitlines()]
    v = judge(rows, a.rounds)
    print(report(v))
    v["table"] = {name(x): c for x, c in v["table"].items()}
    (a.run / "verdict.json").write_text(json.dumps(v, indent=2) + "\n")
    return 2 if v["verdict"] == "VOID" else 0


if __name__ == "__main__":
    sys.exit(main())
