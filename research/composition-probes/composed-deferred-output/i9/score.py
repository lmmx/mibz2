#!/usr/bin/env python3
"""Frozen scorer for bench-composed-deferred-i9 (four-arm composition qualification).

Compares four arms on the i9-10900K:
  stock      (0.5.43)
  pr4252     (#4252 alone)
  pr4250     (#4250 alone)
  both       (#4252 + #4250 + compact BlockOutput ComposedStream)

Verdict rules (evaluated per layout and combined conservatively):
- FAIL_PARITY: any output hash mismatch.
- LOSS: `both` loses to `stock` beyond noise on `wikidata`, or >1.5% on `text`, or >5% on any
  secondary corpus; OR `both` loses to `pr4250` beyond noise on `wikidata`/`text`/`pattern-gen`/
  `joined600`; OR `both` loses to `pr4252` beyond noise on `onebyte`/`onebyte-x8`/`runs4k`/
  `mixed-text-runs` at 1, 4, or 10 threads; OR peak RSS of `both` exceeds `pr4252` by >10% on
  `onebyte-x8`/`runs4k` at 4 or 10 threads.
- PASS: parity clean, no LOSS condition, `both` beats `pr4250` beyond noise in wall time and
  peak RSS on `onebyte-x8` and `runs4k` at 4 and 10 threads, and `both` retains `pr4250`'s
  `wikidata` and `pattern-gen` gains at 4 and 10 threads.
- Otherwise INCONCLUSIVE.
"""

import json
import math
import sys
from collections import defaultdict
from pathlib import Path

T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571,
    6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228,
    11: 2.201, 12: 2.179, 15: 2.131, 20: 2.086, 23: 2.069,
    31: 2.040, 47: 2.012,
}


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
    t = T95.get(n - 1, 1.96)
    return math.exp(mean), math.exp(mean - t * se), math.exp(mean + t * se)


def score(rows: list[dict]) -> dict:
    hashes: dict[str, tuple[int, str]] = {}
    cells = defaultdict(lambda: defaultdict(dict))
    for r in rows:
        key = (r["corpus"], r["mode"], r["threads"], r.get("layout", "D"))
        h = (r["bytes"], r["hash"])
        if r["corpus"] in hashes and hashes[r["corpus"]] != h:
            return {"verdict": "FAIL_PARITY", "corpus": r["corpus"], "got": h, "want": hashes[r["corpus"]]}
        hashes[r["corpus"]] = h
        cells[key][r["arm"]][r["round"]] = r

    issues = []
    required_wins = []
    summary = {}
    for key, by_arm in sorted(cells.items()):
        corpus, mode, threads, layout = key
        if not all(a in by_arm for a in ("stock", "pr4252", "pr4250", "both")):
            continue
        common = sorted(set.intersection(*(set(by_arm[a].keys()) for a in ("stock", "pr4252", "pr4250", "both"))))
        if len(common) < 2:
            issues.append(f"insufficient rounds for {key}")
            continue
        def series(arm: str, field: str) -> list[float]:
            return [by_arm[arm][i][field] for i in common]

        w_vs_stock = paired(series("both", "wall_s"), series("stock", "wall_s"))
        w_vs_4250 = paired(series("both", "wall_s"), series("pr4250", "wall_s"))
        w_vs_4252 = paired(series("both", "wall_s"), series("pr4252", "wall_s"))
        m_vs_4250 = paired(series("both", "rss_kib"), series("pr4250", "rss_kib"))
        m_vs_4252 = paired(series("both", "rss_kib"), series("pr4252", "rss_kib"))
        summary[f"{corpus}|{mode}|T={threads}|{layout}"] = {
            "n": len(common),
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
        if corpus in ("wikidata", "text", "pattern-gen", "joined600") and w_vs_4250[1] > 1.0:
            issues.append(f"LOSS vs pr4250: {key} {w_vs_4250}")
        if corpus in ("onebyte", "onebyte-x8", "runs4k", "mixed-text-runs") and w_vs_4252[1] > 1.0:
            issues.append(f"LOSS vs pr4252: {key} {w_vs_4252}")
        if corpus in ("onebyte-x8", "runs4k") and threads in (4, 10):
            if m_vs_4252[1] > 1.10:
                issues.append(f"LOSS RSS vs pr4252: {key} {m_vs_4252}")
            required_wins.append((key, w_vs_4250[2] < 1.0 and m_vs_4250[2] < 1.0))

    if issues:
        verdict = "LOSS" if any(x.startswith("LOSS") for x in issues) else "INCONCLUSIVE"
    elif required_wins and all(ok for _, ok in required_wins):
        verdict = "PASS"
    else:
        verdict = "INCONCLUSIVE"
    return {"verdict": verdict, "issues": issues, "summary": summary}


def selftest() -> None:
    def mk(corpus, t, arm, w, rss, h="abc"):
        return [{"corpus": corpus, "mode": "read", "threads": t, "layout": "D", "round": i, "arm": arm, "wall_s": w * (1 + 0.002 * (i % 2)), "rss_kib": rss, "bytes": 100, "hash": h} for i in range(6)]
    pass_rows = (
        mk("wikidata", 10, "stock", 1.0, 40) + mk("wikidata", 10, "pr4252", 1.0, 40) + mk("wikidata", 10, "pr4250", 0.87, 50) + mk("wikidata", 10, "both", 0.87, 50)
        + mk("onebyte-x8", 10, "stock", 1.0, 300) + mk("onebyte-x8", 10, "pr4252", 0.30, 30) + mk("onebyte-x8", 10, "pr4250", 0.90, 200) + mk("onebyte-x8", 10, "both", 0.25, 25)
        + mk("runs4k", 10, "stock", 1.0, 16) + mk("runs4k", 10, "pr4252", 0.55, 11) + mk("runs4k", 10, "pr4250", 0.85, 13) + mk("runs4k", 10, "both", 0.50, 11)
    )
    assert score(pass_rows)["verdict"] == "PASS", score(pass_rows)
    loss_rows = list(pass_rows) + mk("onebyte-x8", 4, "stock", 1.0, 300) + mk("onebyte-x8", 4, "pr4252", 0.30, 30) + mk("onebyte-x8", 4, "pr4250", 0.90, 200) + mk("onebyte-x8", 4, "both", 0.90, 200)
    assert score(loss_rows)["verdict"] == "LOSS", score(loss_rows)
    bad_hash = list(pass_rows)
    bad_hash[-1] = dict(bad_hash[-1], hash="def")
    assert score(bad_hash)["verdict"] == "FAIL_PARITY"
    print("score.py selftest: ok")


def main() -> None:
    if len(sys.argv) == 2 and sys.argv[1] == "--selftest":
        selftest()
        return
    if len(sys.argv) != 2:
        sys.exit("usage: score.py RESULTS.jsonl | --selftest")
    rows = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines() if line.strip()]
    print(json.dumps(score(rows), indent=2))


if __name__ == "__main__":
    main()
