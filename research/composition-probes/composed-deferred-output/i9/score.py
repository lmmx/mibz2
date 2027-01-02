#!/usr/bin/env python3
"""Frozen scorer for bench-composed-deferred-i9 (four-arm composition qualification).

Compares four arms on the i9-10900K:
  stock      (0.5.43)
  pr4252     (#4252 alone)
  pr4250     (#4250 alone)
  both       (#4252 + #4250 + compact BlockOutput ComposedStream)

The rows must be exactly the registered grid, or there is no verdict (`Refused`, exit 3): every arm,
corpus, mode, thread count, layout and round once, none missing, doubled or unregistered; each from
its arm's registered commit and the registered input; each with the registered output length and
hash, and finite positive wall time and RSS. The expected outputs are in the recipe, not taken from
the rows, so four arms that are wrong alike are refused too.

Verdict rules (evaluated per layout and combined conservatively):
- LOSS: `both` loses to `stock` beyond noise on `wikidata`, or >1.5% on `text`, or >5% on any
  secondary corpus; OR `both` loses to `pr4250` beyond noise on `wikidata`/`text`/`pattern`/
  `joined600`; OR `both` loses to `pr4252` beyond noise on `onebyte`/`onebyte-x8`/`runs4k`/
  `mixed-text-runs` at 1, 4, or 10 threads; OR peak RSS of `both` exceeds `pr4252` by >10% on
  `onebyte-x8`/`runs4k` at 4 or 10 threads.
- PASS: parity clean, no LOSS condition, `both` beats `pr4250` beyond noise in wall time and
  peak RSS on `onebyte-x8` and `runs4k` at 4 and 10 threads, and `both` retains `pr4250`'s
  `wikidata` and `pattern` gains at 4 and 10 threads.
- Otherwise INCONCLUSIVE.
"""

import json
import math
import sys
from collections import defaultdict
from itertools import product
from pathlib import Path

T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571,
    6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228,
    11: 2.201, 12: 2.179, 15: 2.131, 20: 2.086, 23: 2.069,
    31: 2.040, 47: 2.012,
}


ARMS = ("stock", "pr4252", "pr4250", "both")
RECIPE = Path(__file__).resolve().parents[4] / "bench/cooperative/bench-composed-deferred-i9.json"


class Refused(ValueError):
    """The rows are not the registered run, so they have no verdict."""


def admit(rows: list[dict], spec: dict) -> dict:
    """{(corpus, mode, threads, layout): {arm: [row of round 0, 1, ...]}}, every cell exactly once."""
    m, roles = spec["measure"], spec["roles"]
    if set(roles) != set(ARMS) or set(m["output"]) != set(m["corpora_sha256"]):
        raise Refused("the recipe does not register every arm and output")
    stems = [Path(f).stem for f in m["corpora_sha256"]]
    grid = set(product(ARMS, stems, m["modes"], m["threads"], m["layouts"], range(m["rounds"])))
    seen = {}
    for r in rows:
        try:
            cell = tuple(r[k] for k in ("arm", "corpus", "mode", "threads", "layout", "round"))
            pin, source, got = r["commit"], r["input_sha256"], [r["bytes"], r["hash"]]
            numbers = {k: r[k] for k in ("wall_s", "rss_kib")}
        except KeyError as e:
            raise Refused(f"a row without {e}: {r}") from None
        if any(type(x) is not int for x in cell[3::2]) or cell not in grid:
            raise Refused(f"not a registered cell: {cell}")
        if cell in seen:
            raise Refused(f"twice: {cell}")
        if pin != roles[cell[0]]:
            raise Refused(f"{cell} is from {pin}, not {roles[cell[0]]}")
        file = f"{cell[1]}.bz2"
        if source != m["corpora_sha256"][file]:
            raise Refused(f"{cell} read another input: {source}")
        if got != m["output"][file]:
            raise Refused(f"{cell} gave {got}, not {m['output'][file]}")
        for k, v in numbers.items():
            if type(v) not in (int, float) or not math.isfinite(v) or v <= 0:
                raise Refused(f"{cell} has {k} = {v}")
        seen[cell] = r
    if missing := grid - seen.keys():
        raise Refused(f"{len(missing)} cells missing, such as {min(missing, key=repr)}")
    cells = defaultdict(dict)
    for (arm, *key, _), r in sorted(seen.items(), key=lambda x: x[0][-1]):
        cells[tuple(key)].setdefault(arm, []).append(r)
    return cells


def paired(num: list[float], den: list[float]) -> tuple[float, float, float]:
    n = len(num)
    if n == 0 or n != len(den):
        raise ValueError("mismatched round counts")
    logs = [math.log(max(a, 1e-12) / max(b, 1e-12)) for a, b in zip(num, den)]
    mean = sum(logs) / n
    if n < 2:
        v = math.exp(mean)
        return v, v, v
    var = sum((x - mean) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    t = T95[n - 1]
    return math.exp(mean), math.exp(mean - t * se), math.exp(mean + t * se)


def score(rows: list[dict], spec: dict) -> dict:
    cells = admit(rows, spec)
    issues = []
    required_wins = []
    summary = {}
    for key, by_arm in sorted(cells.items()):
        corpus, mode, threads, layout = key

        def series(arm: str, field: str) -> list[float]:
            return [r[field] for r in by_arm[arm]]

        w_vs_stock = paired(series("both", "wall_s"), series("stock", "wall_s"))
        w_vs_4250 = paired(series("both", "wall_s"), series("pr4250", "wall_s"))
        w_vs_4252 = paired(series("both", "wall_s"), series("pr4252", "wall_s"))
        m_vs_4250 = paired(series("both", "rss_kib"), series("pr4250", "rss_kib"))
        m_vs_4252 = paired(series("both", "rss_kib"), series("pr4252", "rss_kib"))
        summary[f"{corpus}|{mode}|T={threads}|{layout}"] = {
            "n": spec["measure"]["rounds"],
            "both/stock_wall": list(w_vs_stock),
            "both/pr4250_wall": list(w_vs_4250),
            "both/pr4252_wall": list(w_vs_4252),
            "both/pr4250_rss": list(m_vs_4250),
            "both/pr4252_rss": list(m_vs_4252),
        }
        if corpus == "wikidata" and w_vs_stock[1] > 1.0:
            issues.append(f"LOSS wikidata vs stock: {key} {w_vs_stock}")
        if corpus == "text" and w_vs_stock[1] > 1.0 and w_vs_stock[0] > 1.015:
            issues.append(f"LOSS text >1.5% vs stock: {key} {w_vs_stock}")
        if corpus not in ("wikidata", "text") and w_vs_stock[0] > 1.05:
            issues.append(f"LOSS secondary >5% vs stock: {key} {w_vs_stock}")
        if corpus in ("wikidata", "text", "pattern", "joined600") and w_vs_4250[1] > 1.0:
            issues.append(f"LOSS vs pr4250: {key} {w_vs_4250}")
        if corpus in ("onebyte", "onebyte-x8", "runs4k", "mixed-text-runs") and w_vs_4252[1] > 1.0:
            issues.append(f"LOSS vs pr4252: {key} {w_vs_4252}")
        if corpus in ("wikidata", "pattern") and threads in (4, 10) and mode != "slow":
            required_wins.append((key, w_vs_stock[2] < 1.0))
        if corpus in ("onebyte-x8", "runs4k") and threads in (4, 10):
            if m_vs_4252[1] > 1.10:
                issues.append(f"LOSS RSS vs pr4252: {key} {m_vs_4252}")
            required_wins.append((key, w_vs_4250[2] < 1.0 and m_vs_4250[2] < 1.0))

    if issues:
        verdict = "LOSS"
    elif required_wins and all(ok for _, ok in required_wins):
        verdict = "PASS"
    else:
        verdict = "INCONCLUSIVE"
    unmet = ["|".join(map(str, k)) for k, ok in required_wins if not ok]
    return {"verdict": verdict, "issues": issues, "unmet": unmet, "summary": summary}


def selftest(spec: dict) -> None:
    # (wall, RSS) by arm; `both` keeps each parent's gain
    usual = {"stock": (1.0, 40), "pr4252": (1.0, 40), "pr4250": (0.87, 50), "both": (0.87, 50)}
    far = {"stock": (1.0, 300), "pr4252": (0.30, 30), "pr4250": (0.90, 200), "both": (0.25, 25)}
    m = spec["measure"]

    def grid(change: dict | None = None) -> list[dict]:
        rows = []
        for file, mode, t, layout, i, arm in product(
            m["corpora_sha256"], m["modes"], m["threads"], m["layouts"], range(m["rounds"]), ARMS
        ):
            stem = Path(file).stem
            shape = far if stem.startswith(("onebyte", "runs", "mixed")) else usual
            wall, rss = (change or {}).get((stem, t, arm), shape[arm])
            rows.append({
                "arm": arm, "corpus": stem, "mode": mode, "threads": t, "layout": layout, "round": i,
                "commit": spec["roles"][arm], "input_sha256": m["corpora_sha256"][file],
                "bytes": m["output"][file][0], "hash": m["output"][file][1],
                "wall_s": wall * (1 + 0.002 * (i % 2)), "rss_kib": rss,
            })
        return rows

    def verdict(**kw) -> str:
        return score(grid(**kw), spec)["verdict"]

    assert verdict() == "PASS", score(grid(), spec)["issues"]
    assert verdict(change={("onebyte-x8", 4, "both"): (0.90, 200)}) == "LOSS"
    assert verdict(change={("wikidata", 10, "both"): (1.02, 50)}) == "LOSS"
    flat = {("wikidata", 10, a): (1.0, 50) for a in ("pr4250", "both")}
    assert verdict(change=flat) == "INCONCLUSIVE", "a lost Wikidata gain passes"

    whole = grid()
    n = len(whole) // 2
    other = spec["roles"]["stock"]
    row = next(i for i, r in enumerate(whole) if r["arm"] == "both")

    def edit(**kw) -> list[dict]:
        return [{**r, **kw} if i == row else r for i, r in enumerate(whole)]

    without = lambda k: [{a: b for a, b in r.items() if i != row or a != k} for i, r in enumerate(whole)]
    wrong = {
        "nothing": [],
        "one row missing": whole[:n] + whole[n + 1 :],
        "one arm missing": [r for r in whole if r["arm"] != "pr4252"],
        "one cell missing": [r for r in whole if (r["corpus"], r["threads"]) != ("wikidata", 10)],
        "the last round missing": [r for r in whole if r["round"] != m["rounds"] - 1],
        "a row twice": whole + [whole[n]],
        "a row twice, in place of another": whole[:n] + [whole[n + 1]] + whole[n + 1 :],
        "a round too many": whole + [{**whole[n], "round": m["rounds"]}],
        "an unregistered arm": whole + [{**whole[n], "arm": "both-naive"}],
        "another commit": edit(commit=other),
        "a short commit": edit(commit=spec["roles"]["both"][:12]),
        "no commit": without("commit"),
        "another input": edit(input_sha256="0" * 64),
        "no input hash": without("input_sha256"),
        "another output": edit(hash="0" * 16),
        "another length": edit(bytes=1),
        "the same wrong output from every arm": [{**r, "hash": "0" * 16} for r in whole],
        "no time": edit(wall_s=None),
        "a time of zero": edit(wall_s=0.0),
        "a time that is not a number": edit(wall_s=float("nan")),
        "no RSS": edit(rss_kib=0),
    }
    for what, rows in wrong.items():
        try:
            got = score(rows, spec)["verdict"]
        except Refused:
            continue
        raise AssertionError(f"scored a run with {what}: {got}")
    print(f"score.py selftest: ok ({len(wrong)} broken runs refused)")


def main() -> None:
    if len(sys.argv) == 2 and sys.argv[1] == "--selftest":
        selftest(json.loads(RECIPE.read_text()))
        return
    if len(sys.argv) != 2:
        sys.exit("usage: score.py RESULTS.jsonl | --selftest")
    rows = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines() if line.strip()]
    try:
        print(json.dumps(score(rows, json.loads(RECIPE.read_text())), indent=2))
    except Refused as e:
        print(f"refused, no verdict: {e}", file=sys.stderr)
        sys.exit(3)


if __name__ == "__main__":
    main()
