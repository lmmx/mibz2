#!/usr/bin/env python3
"""test_score.py: score.py's rules on made rows, one change at a time"""

import contextlib
import copy
import io
import json
import random
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import run  # noqa: E402
import score  # noqa: E402

EXPECTED: dict = {}


def where(p):
    n = int(p[1:])
    return {"cores": n, "cpus": n} if p[0] == "p" else {"cores": 10, "cpus": 20}


def route(p, a, late=False):
    if p in run.ADMITTED and a == "pool" and not late:
        return "pool"
    return "direct" if p in ("p10", "u10") else "stream"


def rows(change=lambda p, c, a: 1.0, rss=lambda p, c, a: 1.0) -> list[dict]:
    rng, out = random.Random(1), []
    for (p, name), (arms, laps) in score.planned("judge").items():
        c = name.removesuffix(", aligned build")
        late, names = (
            c.endswith("damaged"),
            [x.stem for x in run.files(c, Path("c"))] or ["s00", "s01"],
        )
        for r in range(12):
            for a in arms:
                gain = 0.6 if a != "shipped" and p in run.ADMITTED else 1.0
                ms = 100 * (1.5 if late and a == "pool" else gain) * change(p, name, a)
                calls = [
                    {"file": i, "out": 0 if late else 5, "hash": "e" if late else "h",
                     "route": route(p, a, late), "call_ms": ms * rng.uniform(0.995, 1.005), "free_ms": 0.0}
                    for _ in range(laps) for i in range(len(names))
                ]  # fmt: skip
                for n in names:
                    EXPECTED[n] = [5, "h"]
                out.append({"placement": p, "cell": c, "build": "jcc32" if name != c else "default", "arm": a, "round": r, "threads": int(p[1:]), "chosen": False, "quota": "Unlimited", **where(p),
                            "files": names, "calls": calls, "hwm_kib": 300 * 1024 * rss(p, name, a), "wall_ms": ms, "cpu_ms": ms})  # fmt: skip
    return out


def errors(differ: str = "") -> list[dict]:
    return [
        {"placement": p, "build": b, "cases": 9, "errors": 8, "chosen": False, "quota": "Unlimited", **where(p),
         "route": route(p, b), "digest": "x" if (p, b) == (differ, "pool") else "d"}
        for p in run.ADMITTED + run.GUARDS
        for b in ("base", "pool")
    ]  # fmt: skip


def failing(r: list[dict]) -> list[str]:
    assert not score.faults(r, errors(), EXPECTED, "judge")
    g = score.group(r)
    return [p for p in run.ADMITTED if score.placement(g, p)]


def one(p, c, by):
    return lambda q, d, a: by if (q, d, a) == (p, c, "pool") else 1.0


def verdict(r: list[dict], e: list[dict] | None = None) -> str:
    """The last line of `judge`'s verdict, by `score.main` itself"""
    with tempfile.TemporaryDirectory() as t:
        paths = [Path(t) / n for n in ("rows", "errors", "expected")]
        for p, v in zip(paths, (r, e or errors()), strict=False):
            p.write_text("\n".join(map(json.dumps, v)))
        paths[2].write_text(json.dumps(EXPECTED))
        sys.argv = ["score.py", "judge", *map(str, paths)]
        said = io.StringIO()
        with contextlib.redirect_stdout(said), contextlib.suppress(SystemExit):
            score.main()
    return next(x for x in said.getvalue().splitlines() if x.startswith(("ADMIT", "HOLD", "VOID")))


def whole_run() -> None:
    every = "p1, p2, p3, p4, p5, u2, u3, u4, u5, u6, u7"
    ends = "WHOLE_POOL_PINNED_TO = {}, WHOLE_POOL_SHARED_TO = {}"
    good = rows()
    assert verdict(good) == f"ADMIT({every}): " + ends.format(5, 7)
    lost = rows(one("u4", "wikidata", 2.0))
    assert verdict(lost) == "ADMIT(p1, p2, p3, p4, p5, u2, u3): " + ends.format(5, 3)
    unpinned = rows(lambda p, c, a: 2.0 if p == "u2" and a == "pool" else 1.0)
    assert verdict(unpinned) == "ADMIT(p1, p2, p3, p4, p5): " + ends.format(5, "none")
    none = rows(lambda p, c, a: 2.0 if p in ("p1", "u2") and a == "pool" else 1.0)
    assert verdict(none) == "HOLD (placements that would be admitted: none)"
    held = f"HOLD (placements that would be admitted: {every})"
    assert verdict(good, errors("u4")) == held
    slow = lambda p, c, a: 1.02 if p == "p6" and a == "pool" else 1.0  # noqa: E731
    assert verdict(rows(slow)) == held
    # a guard too noisy to say, in both builds
    noisy = copy.deepcopy(good)
    for r in noisy:
        if r["placement"] == "u8" and r["cell"] == "wikidata-x4" and r["arm"] == "pool":
            for c in r["calls"]:
                c["call_ms"] *= 1.1 if r["round"] % 2 else 0.92
    assert score.guard(score.group(noisy))[0] == "UNCLEAR" and verdict(noisy) == held
    # 20% more of a small peak is under the 16 MiB floor
    small = copy.deepcopy(good)
    for r in small:
        if r["cell"] == "random":
            r["hwm_kib"] = 20 * 1024 * (1.2 if r["arm"] == "pool" else 1.0)
    assert failing(small) == []
    # what voids: each in one row
    for pick, change in (
        (lambda r: r["arm"] == "shipped" and r["placement"] == "p1", {"route": "pool"}),
        (lambda r: r["cell"].endswith("damaged"), {"route": "pool"}),
    ):
        r = copy.deepcopy(good)
        next(x for x in r if pick(x))["calls"][0].update(change)
        assert verdict(r) == "VOID"
    r = copy.deepcopy(good)
    for x in r:
        if x["placement"] == "u8":
            for c in x["calls"]:
                c["route"] = "pool"
    assert verdict(r) == "VOID"
    r = copy.deepcopy(good)
    next(x for x in r if x["placement"] == "u3").update(cores=4, cpus=4)
    assert verdict(r) == "VOID"
    assert verdict([x for x in good if x["round"] < 10]) == "VOID"
    e = errors()
    e[0]["quota"] = "Unknown"
    assert verdict(good, e) == "VOID"


def main() -> None:
    good = rows()
    assert failing(good) == [] and score.guard(score.group(good))[0] == "UNCHANGED"
    assert score.parity(errors()) == [] and score.parity(errors("u4")) == ["u4"]
    # each rule, just past its limit and just within it (the made gain is 0.6)
    assert failing(rows(one("p2", "distinct-331", 0.985 / 0.6))) == ["p2"]
    assert failing(rows(one("p2", "distinct-331", 0.96 / 0.6))) == []
    assert failing(rows(one("u3", "text", 1.03 / 0.6))) == ["u3"]
    assert failing(rows(one("u5", "text, aligned build", 1.03 / 0.6))) == ["u5"]
    assert failing(rows(one("u5", "wikidata, aligned build", 0.985 / 0.6))) == ["u5"]
    assert failing(rows(one("u3", "text", 1.01 / 0.6))) == []
    assert failing(rows(one("p4", "random", 1.07 / 0.6))) == ["p4"]
    assert failing(rows(one("p4", "random", 1.04 / 0.6))) == []
    assert failing(rows(one("p1", "wikidata, damaged", 2.1 / 1.5))) == ["p1"]
    assert failing(rows(one("p1", "wikidata, damaged", 1.9 / 1.5))) == []
    assert failing(rows(rss=one("u7", "wikidata-x4", 1.2))) == ["u7"]
    assert failing(rows(rss=one("u7", "wikidata-x4", 1.05))) == []
    slow = copy.deepcopy(good)
    for r in slow:
        if (r["placement"], r["cell"], r["arm"]) == ("p3", "wikidata", "pool"):
            r["calls"][0]["call_ms"] = 104.0
    assert failing(slow) == ["p3"]
    assert failing(rows(rss=one("p5", "wikidata, damaged", 1.2))) == ["p5"]

    def both(p, c, by, aligned):
        return lambda q, d, a: (
            {c: by, c + score.ALIGNED: aligned}.get(d, 1.0) if (q, a) == (p, "pool") else 1.0
        )

    for by, aligned, want in (
        (1.02, 1.02, "SLOWER"),
        (1.02, 1.0, "UNCHANGED"),
        (1.005, 1.005, "UNCHANGED"),
    ):
        g = score.group(rows(both("u10", "wikidata-x4", by, aligned)))
        assert score.guard(g)[0] == want
    # only what two upper ends can express
    every = run.ADMITTED
    assert score.admitted(every) == every
    assert score.admitted([p for p in every if p != "u4"]) == [*run.PINNED, "u2", "u3"]
    assert score.admitted([p for p in every if p not in ("p1", "u2")]) == []
    # checks that void
    for spoil in (
        lambda r: r[0]["calls"][0].update(hash="no"),
        lambda r: r[0].update(chosen=True),
        lambda r: r[0].update(quota="Unknown"),
        lambda r: r[0].update(cpus=4, cores=4),
        lambda r: next(x for x in r if x["arm"] == "pool")["calls"][0].update(route="stream"),
        lambda r: next(x for x in r if x["placement"] == "u8")["calls"][0].update(route="pool"),
        lambda r: r[0].update(threads=9),
        lambda r: r.pop(),
        lambda r: next(x for x in r if "damaged" in x["cell"])["calls"][0].update(hash="other"),
    ):
        r = copy.deepcopy(good)
        spoil(r)
        assert score.faults(r, errors(), EXPECTED, "judge")
    assert score.faults(good, errors()[1:], EXPECTED, "judge")
    base = [e | {"route": "stream"} if e["placement"] == "p5" else e for e in errors()]
    assert score.faults(good, base, EXPECTED, "judge")
    for n in (1, 2, 3):
        arms = list("abc")[:n]
        seen = [run.order(arms, r) for r in range(12)]
        for a in arms:
            for b in arms:
                assert a == b or sum(o.index(a) < o.index(b) for o in seen) == 6
    whole_run()
    print("score.py: every rule and check behaves as registered")


if __name__ == "__main__":
    main()
