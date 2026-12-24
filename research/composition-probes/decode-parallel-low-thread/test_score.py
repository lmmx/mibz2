#!/usr/bin/env python3
"""test_score.py: score.py's rules on made rows, one change at a time"""

import copy
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import run  # noqa: E402
import score  # noqa: E402

EXPECTED: dict = {}


def rows(change=lambda p, c, a: 1.0, rss=lambda p, c, a: 1.0) -> list[dict]:
    rng, out = random.Random(1), []
    for (p, name), (arms, laps) in score.planned("judge").items():
        c = name.removesuffix(", aligned build")
        late, names = (
            c.endswith("damaged"),
            [x.stem for x in run.files(c, Path("c"))] or ["s00", "s01"],
        )
        for r in range(24 if p in run.GUARDS else 12):
            for a in arms:
                gain = 0.6 if a != "shipped" and p in run.ADMITTED else 1.0
                ms = 100 * (1.5 if late and a == "pool" else gain) * change(p, name, a)
                calls = [
                    {"file": i, "out": 0 if late else 5, "hash": "e" if late else "h",
                     "call_ms": ms * rng.uniform(0.995, 1.005), "free_ms": 0.0}
                    for _ in range(laps) for i in range(len(names))
                ]  # fmt: skip
                for n in names:
                    EXPECTED[n] = [5, "h"]
                out.append({"placement": p, "cell": c, "build": "jcc32" if name != c else "default", "arm": a, "round": r, "threads": int(p[1:]), "shared": False,
                            "files": names, "calls": calls, "hwm_kib": 300 * 1024 * rss(p, name, a), "wall_ms": ms, "cpu_ms": ms})  # fmt: skip
    return out


def errors(differ: str = "") -> list[dict]:
    return [
        {"placement": p, "build": b, "cases": 9, "errors": 8, "digest": "x" if (p, b) == (differ, "pool") else "d"}
        for p in run.ADMITTED + run.GUARDS
        for b in ("base", "pool")
    ]  # fmt: skip


def failing(r: list[dict]) -> list[str]:
    assert not score.faults(r, errors(), EXPECTED, "judge")
    g = score.group(r)
    return [p for p in run.ADMITTED if score.placement(g, p)]


def one(p, c, by):
    return lambda q, d, a: by if (q, d, a) == (p, c, "pool") else 1.0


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
    assert score.guard(score.group(rows(one("u10", "wikidata-x4", 1.02))))[0] == "SLOWER"
    assert score.guard(score.group(rows(one("u10", "wikidata-x4", 1.005))))[0] == "UNCHANGED"
    # checks that void
    for spoil in (
        lambda r: r[0]["calls"][0].update(hash="no"),
        lambda r: r[0].update(shared=True),
        lambda r: r[0].update(threads=9),
        lambda r: r.pop(),
        lambda r: next(x for x in r if "damaged" in x["cell"])["calls"][0].update(hash="other"),
    ):
        r = copy.deepcopy(good)
        spoil(r)
        assert score.faults(r, errors(), EXPECTED, "judge")
    assert score.faults(good, errors()[1:], EXPECTED, "judge")
    for n in (1, 2, 3):
        arms = list("abc")[:n]
        seen = [run.order(arms, r) for r in range(12)]
        for a in arms:
            for b in arms:
                assert a == b or sum(o.index(a) < o.index(b) for o in seen) == 6
    print("score.py: every rule and check behaves as registered")


if __name__ == "__main__":
    main()
