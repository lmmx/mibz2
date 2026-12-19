#!/usr/bin/env python3
"""Score bench-v6-in-context-i9 under the rule frozen in ../README.md ("Frozen rule").

For each powered arm against base, per build and cell: the geometric mean of the rounds'
paired arm/base wall ratios and its 95% t-interval (bench/report.py's convention), peak RSS
medians, and the whole-process perf stat cycles at 1T (Welch interval; diagnosis). Verdict per
arm: KEEP iff wikidata/1T's interval lies wholly below 1.000 in both builds, no other cell's
interval lies wholly above 1.000, every decode was byte-exact and no cell's median peak RSS
rose more than 1% at 1T / 5% at 10T (the claim's frozen wording; the paired RSS interval is
printed as diagnosis); otherwise NOT SHOWN. Standard library only.

    python3 score.py RUN_DIR [--smoke]
"""

from __future__ import annotations

import json
import math
import re
import statistics
import sys
from pathlib import Path

CELLS = [("wikidata", 1), ("wikidata", 10), ("text", 1), ("text", 10)]
BUILDS = ["default", "jcc32"]
RSS_SLACK = {1: 0.01, 10: 0.05}

# two-sided 97.5% quantiles of Student's t, by degrees of freedom (exact to 3 decimals)
_T = {1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262,
      10: 2.228, 11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145, 15: 2.131, 16: 2.120, 17: 2.110,
      18: 2.101, 19: 2.093, 20: 2.086, 25: 2.060, 30: 2.042, 40: 2.021, 50: 2.009, 60: 2.000,
      80: 1.990, 100: 1.984, 120: 1.980}


def t975(df: int) -> float:
    if df <= 0:
        return float("inf")
    keys = sorted(_T)
    for k in keys:
        if df <= k:
            return _T[k]
    return 1.96


def arm_of(label: str) -> str:
    if label == "mibz2":
        return "base"
    m = re.search(r"cargo-ab-(.+?)-(default|jcc32)/", label)
    return m.group(1) if m else label


def geo_ci(logs: list[float]) -> tuple[float, float, float]:
    n = len(logs)
    m = statistics.fmean(logs)
    if n < 2:
        return math.exp(m), float("nan"), float("nan")
    h = t975(n - 1) * statistics.stdev(logs) / math.sqrt(n)
    return math.exp(m), math.exp(m - h), math.exp(m + h)


def load_runs(path: Path) -> dict[int, dict[str, dict]]:
    rounds: dict[int, dict[str, dict]] = {}
    for line in path.read_text().splitlines():
        if not line.strip():
            continue
        rec = json.loads(line)
        rounds.setdefault(int(rec["round"]), {})[arm_of(rec["arm"])] = rec
    return rounds


def perf_cycles(run: Path, build: str, arm: str) -> list[float]:
    out = []
    for csv in sorted((run / "perf").glob(f"{build}-{arm}-*.csv")):
        for line in csv.read_text().splitlines():
            parts = line.split(",")
            if len(parts) > 2 and parts[2] == "cycles" and parts[0].replace(".", "").isdigit():
                out.append(float(parts[0]))
    return out


def welch(a: list[float], b: list[float]) -> tuple[float, float, float] | None:
    """Ratio of means b/a with a delta-method 95% interval (Welch-Satterthwaite df)."""
    if len(a) < 2 or len(b) < 2:
        return None
    ma, mb = statistics.fmean(a), statistics.fmean(b)
    va, vb = statistics.variance(a) / len(a), statistics.variance(b) / len(b)
    df = (va + vb) ** 2 / ((va**2) / (len(a) - 1) + (vb**2) / (len(b) - 1)) if va + vb > 0 else 1e9
    se = math.sqrt(va + vb)
    t = t975(int(df))
    d = mb - ma
    return mb / ma, (ma + d - t * se) / ma, (ma + d + t * se) / ma


def main(argv: list[str]) -> int:
    run = Path(argv[0])
    smoke = "--smoke" in argv
    arms_cfg = json.loads((run / "arms.json").read_text())
    powered = [a["name"] for a in arms_cfg["arms"] if a["powered"]]
    exact = [json.loads(x) for x in (run / "exactness.jsonl").read_text().splitlines() if x.strip()]
    all_exact = bool(exact) and all(r["ok"] for r in exact)
    lines = [f"exactness: {sum(r['ok'] for r in exact)}/{len(exact)} decodes byte-exact"]
    verdicts = []
    for arm in powered:
        keep = all_exact
        why = [] if all_exact else ["not byte-exact"]
        for build in BUILDS:
            for corpus, t in CELLS:
                path = run / f"runs-{build}-{corpus}-{t}t.jsonl"
                if not path.exists():
                    keep, why = False, why + [f"missing {path.name}"]
                    continue
                rounds = load_runs(path)
                pairs = [r for r in rounds.values() if "base" in r and arm in r]
                bad = [r for r in pairs if r["base"].get("err") or r[arm].get("err")]
                logs = [math.log(r[arm]["wall"] / r["base"]["wall"]) for r in pairs]
                g, lo, hi = geo_ci(logs)
                cpu = [math.log(r[arm]["cpu"] / r["base"]["cpu"]) for r in pairs if r[arm].get("cpu") and r["base"].get("cpu")]
                gc, clo, chi = geo_ci(cpu) if cpu else (float("nan"),) * 3
                rb = statistics.median(r["base"]["rss_kb"] for r in pairs)
                ra = statistics.median(r[arm]["rss_kb"] for r in pairs)
                rlogs = [math.log(r[arm]["rss_kb"] / r["base"]["rss_kb"]) for r in pairs]
                _, rlo, rhi = geo_ci(rlogs)
                rss_ok = ra <= rb * (1 + RSS_SLACK[t])
                lines.append(
                    f"{arm} {build} {corpus}/{t}T n={len(pairs)}: wall {g:.4f} [{lo:.4f}, {hi:.4f}]"
                    f"  cpu {gc:.4f} [{clo:.4f}, {chi:.4f}]  rss {rb:.0f} -> {ra:.0f} kB [{rlo:.4f}, {rhi:.4f}]"
                    + (f"  errors {len(bad)}" if bad else "")
                )
                if bad:
                    keep, why = False, why + [f"{build} {corpus}/{t}T errors"]
                if not rss_ok:
                    keep, why = False, why + [f"{build} {corpus}/{t}T peak RSS [{rlo:.4f}, {rhi:.4f}]"]
                if (corpus, t) == ("wikidata", 1):
                    if not hi < 1.0:
                        keep, why = False, why + [f"{build} wikidata/1T interval reaches {hi:.4f}"]
                elif lo > 1.0:
                    keep, why = False, why + [f"{build} {corpus}/{t}T regresses [{lo:.4f}, {hi:.4f}]"]
            base_c = perf_cycles(run, build, "base")
            arm_c = perf_cycles(run, build, arm)
            w = welch(base_c, arm_c)
            if w:
                lines.append(
                    f"{arm} {build} perf stat 1T cycles (n={len(base_c)}/{len(arm_c)}): "
                    f"{w[0]:.4f} [{w[1]:.4f}, {w[2]:.4f}] (diagnosis)"
                )
        verdicts.append(f"{arm}: {'KEEP' if keep else 'NOT SHOWN'}" + ("" if keep else f" ({'; '.join(why)})"))
    lines += additivity(run, arms_cfg)
    print("\n".join(lines))
    out = ("SMOKE (not evidence) " if smoke else "") + " | ".join(verdicts)
    print(out)
    return 0


COMPOSITES = [("v6b_t5", "v6b", "t5")]


def additivity(run: Path, arms_cfg) -> list[str]:
    """Interaction of each composite: per round, log(c/base) - log(a/base) - log(b/base), its
    geometric mean and 95% t-interval. Contains 1: the gains add; wholly below 1: the composite
    beats the product of its parts; wholly above 1: the parts interfere."""
    names = {a["name"] for a in arms_cfg["arms"] if a["powered"]}
    out = []
    for c, a, b in COMPOSITES:
        if not {c, a, b} <= names:
            continue
        for build in BUILDS:
            for corpus, t in CELLS:
                path = run / f"runs-{build}-{corpus}-{t}t.jsonl"
                if not path.exists():
                    continue
                rs = [r for r in load_runs(path).values() if all(k in r for k in ("base", a, b, c))]
                if len(rs) < 2:
                    continue
                L = lambda r, k: math.log(r[k]["wall"] / r["base"]["wall"])  # noqa: E731
                inter = [L(r, c) - L(r, a) - L(r, b) for r in rs]
                g, lo, hi = geo_ci(inter)
                pa = math.exp(statistics.fmean(L(r, a) for r in rs))
                pb = math.exp(statistics.fmean(L(r, b) for r in rs))
                pc = math.exp(statistics.fmean(L(r, c) for r in rs))
                kind = "interfere" if lo > 1.0 else "exceed the sum" if hi < 1.0 else "add"
                out.append(f"additivity {c} = {a} x {b}, {build} {corpus}/{t}T n={len(rs)}: {a} {pa:.4f}, "
                           f"{b} {pb:.4f}, product {pa * pb:.4f}, {c} {pc:.4f}; interaction {g:.4f} "
                           f"[{lo:.4f}, {hi:.4f}]: the gains {kind}")
    return out


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
