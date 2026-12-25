#!/usr/bin/env python3
"""Frozen C6 scorer for low-thread-open-unification's worker-only rescue (ADOPTION.md).

    python3 research/low-thread-worker-only-adopt/score.py BUNDLE.tar.gz
    python3 research/low-thread-worker-only-adopt/score.py --samples SAMPLES.jsonl

Verifies the final cooperative bundle through bench/cooperative.py `verify_bundle`,
bench/coop_measure.py `verify_grid`, and the committed plan's `registration_digest` and `roles`,
then applies the frozen stop_test decision rule:

  - INVALID if bundle/grid/hash/plan verification fails, or if any (corpus, threads) cell
    fails the stability (`base` IQR/median <= 0.20) validity gate;
  - a cell is *readable* unless its A/A (`mibz2/cand`) wall 95% interval lies wholly outside
    [0.98, 1.02] ([0.97, 1.03] for `runs`): #2663's rule, as the OSF and u8-handover
    registrations use it (amended before any data, 15 December 2026; the earlier all-cells
    "A/A interval contains 1" gate made a null bundle INVALID with probability up to ~40%);
  - STOP if bench/primary_tradeoff.assess over the *readable* Wikidata and text cells is
    neither `none` nor `delegated` (PERFORMANCE-POLICY §2 rule 2), or a readable `wikidata-x4` or
    `wikidata-distinct-1200` cell loses beyond noise (wall 95% CI lower > 1.00; assessed under
    the policy's Wikidata name, and never counted as a gain), or a readable secondary
    (`runs`, `records`, `random`) cell has wall 95% CI lower > 1.02, or any cell's median peak
    RSS ratio > 1.10 (§2 rule 4);
  - else INCONCLUSIVE if an unreadable cell shows such a loss (a Wikidata, no-loss or text wall
    lower bound > 1.00, or a secondary wall lower bound > 1.02), or a primary or no-loss corpus
    has no readable cell (never a pass; next is the smallest justified redesign, not an unchanged
    rerun);
  - else PASS iff some *readable* `wikidata` (x1) cell's wall 95% CI upper < 0.98;
  - STOP otherwise (every failing clause named).

`--samples` scores raw `ab run` JSONL records (rehearsal only; never evidence).
"""

from __future__ import annotations

import json
import statistics
import sys
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "bench"))
sys.path.insert(0, str(ROOT / "frontier" / "tools"))

import coop_decoder  # noqa: E402
import coop_measure  # noqa: E402
import cooperative  # noqa: E402
import experiment_lifecycle  # noqa: E402
import primary_tradeoff  # noqa: E402

RECIPE = "bench-low-thread-worker-only-i9"
PRIMARY = "wikidata"
TEXT = "text"
# Wikidata inputs that must not lose and cannot supply the gain (added before any data, 24
# December 2026). primary_tradeoff.assess knows one Wikidata name, so a loss here is passed to
# it as PRIMARY's.
NO_LOSS = ("wikidata-x4", "wikidata-distinct-1200")
GUARDS = ("runs", "records", "random")
ALL_CORPORA = (PRIMARY, *NO_LOSS, TEXT, *GUARDS)
THREADS = (2, 3)
EXPECTED_ROUNDS = 24

HASHES = {
    "wikidata": "a8830caee5c511a6",
    "wikidata-x4": "0bb184f44d120804",
    "wikidata-distinct-1200": "4a44f05c9ad89fd6",
    "text": "fc777964fd9417b8",
    "runs": "2327458fba6bc7db",
    "records": "077c6c54f38afda7",
    "random": "bb2c86aa2b3fdab2",
}

PRIMARY_UPPER_MAX = 0.98
GUARD_LOWER_MAX = 1.02
RSS_MAX = 1.10
STABILITY_IQR_MAX = 0.20


def arm_name(arm: str) -> str:
    """Strip the `@EXE` suffix from an ab arm name."""
    return arm.split("@", 1)[0]


def stem(path: str) -> str:
    """Corpus stem matching ab's file field."""
    return Path(path).stem


def iqr_over_median(xs: list[float]) -> float:
    """Interquartile range divided by median."""
    q = statistics.quantiles(xs, n=4)
    return (q[2] - q[0]) / statistics.median(xs)


def load_bundle(tarball: str | Path, recipe_path: Path | None = None) -> list[dict]:
    """Verify a final bundle, its grid, and its plan identity, and return its ordered samples."""
    tarball = Path(tarball)
    cooperative.verify_bundle(tarball)
    plan = None
    batches = []
    with tarfile.open(tarball, mode="r:gz") as tf:
        for m in tf.getmembers():
            if not m.isfile():
                continue
            parts = m.name.split("/")
            if len(parts) == 2 and parts[1] == "plan.json":
                plan = json.load(tf.extractfile(m))
            elif len(parts) == 2 and parts[1].startswith("batch-") and parts[1].endswith(".json"):
                if parts[1] != "batch_receipt.json":
                    batches.append((parts[1], json.load(tf.extractfile(m))))
    if plan is None:
        raise ValueError(f"{tarball}: missing plan.json")
    committed_path = recipe_path or (ROOT / "bench" / "cooperative" / f"{RECIPE}.json")
    committed = json.loads(committed_path.read_text())
    if experiment_lifecycle.registration_digest(plan) != experiment_lifecycle.registration_digest(
        committed
    ) or plan.get("roles") != committed.get("roles"):
        raise ValueError(f"{tarball}: bundle plan does not match committed {RECIPE}")
    batches.sort(key=lambda kv: kv[0])
    records = [rec for _, rec in batches]
    return coop_measure.verify_grid(plan, records)


def load_samples(jsonl: str | Path) -> list[dict]:
    """Load raw ab run JSONL rows (rehearsal only, never evidence)."""
    out = []
    for line in Path(jsonl).read_text().splitlines():
        if not line.strip():
            continue
        rec = json.loads(line)
        if "arm" in rec and "round" in rec and ("file" in rec or "corpus" in rec):
            out.append(rec)
    return out


def summarise(
    samples: list[dict],
    expected_corpora: tuple[str, ...] = ALL_CORPORA,
    min_rounds: int = EXPECTED_ROUNDS,
    expected_threads: tuple[int, ...] = THREADS,
) -> dict:
    """Compute per-(corpus, threads) paired statistics, validity flags, and the frozen verdict."""
    by: dict[tuple[str, int], dict[str, dict[int, dict]]] = {}
    for s in samples:
        if s.get("termination", "success") != "success" or s.get("err"):
            return {
                "verdict": "INVALID",
                "reasons": [
                    f"run error in round {s.get('round')} arm {s.get('arm')}: {s.get('err')}"
                ],
                "cells": {},
            }
        t = s.get("threads")
        if t not in expected_threads:
            return {
                "verdict": "INVALID",
                "reasons": [f"unexpected thread count {t} (expected {list(expected_threads)})"],
                "cells": {},
            }
        c = stem(s.get("file") or s["corpus"])
        want_hash = HASHES.get(c)
        if want_hash is not None and s.get("hash") != want_hash:
            return {
                "verdict": "INVALID",
                "reasons": [f"{c}/{t}: output hash {s.get('hash')} != expected {want_hash}"],
                "cells": {},
            }
        by.setdefault((c, t), {}).setdefault(arm_name(s["arm"]), {})[int(s["round"])] = s

    missing = [f"{c}/{t}" for c in expected_corpora for t in expected_threads if (c, t) not in by]
    if missing:
        return {"verdict": "INVALID", "reasons": [f"missing registered cells: {missing}"], "cells": {}}

    cells_out: dict[str, dict] = {}
    invalid_reasons: list[str] = []
    stop_reasons: list[str] = []

    for c in expected_corpora:
        for t in expected_threads:
            key = f"{c}/{t}"
            arms = by[(c, t)]
            absent = [req for req in ("mibz2", "cand", "base") if req not in arms]
            if absent:
                invalid_reasons.append(f"{key}: missing arms {absent}")
                continue
            rounds = sorted(set(arms["mibz2"]) & set(arms["cand"]) & set(arms["base"]))
            if len(rounds) < min_rounds:
                invalid_reasons.append(
                    f"{key}: only {len(rounds)} paired rounds (need >= {min_rounds})"
                )
                continue

            wall_ratios = [arms["cand"][r]["wall"] / arms["base"][r]["wall"] for r in rounds]
            cpu_ratios = [arms["cand"][r]["cpu"] / arms["base"][r]["cpu"] for r in rounds]
            aa_ratios = [arms["mibz2"][r]["wall"] / arms["cand"][r]["wall"] for r in rounds]
            rss_ratios = [arms["cand"][r]["rss_kb"] / arms["base"][r]["rss_kb"] for r in rounds]

            wall_ci = coop_decoder.geo_ci(wall_ratios)
            cpu_ci = coop_decoder.geo_ci(cpu_ratios)
            aa_ci = coop_decoder.geo_ci(aa_ratios)
            rss_ci = coop_decoder.geo_ci(rss_ratios)

            base_med_rss = statistics.median(arms["base"][r]["rss_kb"] for r in rounds)
            cand_med_rss = statistics.median(arms["cand"][r]["rss_kb"] for r in rounds)
            base_iqr = iqr_over_median([arms["base"][r]["wall"] for r in rounds])

            aa_band = 0.03 if c == "runs" else 0.02
            # #2663's readability: unreadable only when the whole A/A interval is outside the
            # band. Not a validity gate: an unreadable cell supplies no gain, and a loss there
            # makes the bundle INCONCLUSIVE rather than passing
            readable = not (aa_ci[1] > 1.0 + aa_band or aa_ci[2] < 1.0 - aa_band)
            stable_ok = base_iqr <= STABILITY_IQR_MAX
            if not stable_ok:
                invalid_reasons.append(
                    f"{key}: base wall IQR/median {base_iqr:.4f} > {STABILITY_IQR_MAX:.2f}"
                )

            cells_out[key] = {
                "corpus": c,
                "threads": t,
                "n": len(rounds),
                "wall_gm": wall_ci[0],
                "wall_lo": wall_ci[1],
                "wall_hi": wall_ci[2],
                "wall_below_one": sum(1 for v in wall_ratios if v < 1.0),
                "cpu_gm": cpu_ci[0],
                "cpu_lo": cpu_ci[1],
                "cpu_hi": cpu_ci[2],
                "rss_median_ratio": cand_med_rss / base_med_rss,
                "rss_gm": rss_ci[0],
                "rss_lo": rss_ci[1],
                "rss_hi": rss_ci[2],
                "aa_gm": aa_ci[0],
                "aa_lo": aa_ci[1],
                "aa_hi": aa_ci[2],
                "base_med_wall": statistics.median(arms["base"][r]["wall"] for r in rounds),
                "cand_med_wall": statistics.median(arms["cand"][r]["wall"] for r in rounds),
                "base_med_rss_kb": base_med_rss,
                "cand_med_rss_kb": cand_med_rss,
                "base_iqr_over_median": base_iqr,
                "aa_band": aa_band,
                "readable": readable,
                "valid": stable_ok,
            }

    if invalid_reasons:
        return {"verdict": "INVALID", "reasons": invalid_reasons, "cells": cells_out}

    readable = {k: v for k, v in cells_out.items() if v["readable"]}
    unreadable = {k: v for k, v in cells_out.items() if not v["readable"]}
    primary = [
        {"corpus": v["corpus"], "threads": v["threads"], "point": v["wall_gm"],
         "lo": v["wall_lo"], "hi": v["wall_hi"]}
        for v in readable.values()
        if v["corpus"] in (PRIMARY, TEXT)
    ]
    lost = [
        v for v in readable.values() if v["corpus"] in NO_LOSS and v["wall_lo"] > 1.0
    ]
    primary += [
        {"corpus": PRIMARY, "threads": v["threads"], "point": v["wall_gm"],
         "lo": v["wall_lo"], "hi": v["wall_hi"]}
        for v in lost
    ]
    tradeoff, tradeoff_lines = primary_tradeoff.assess(primary)
    if tradeoff not in ("none", "delegated"):
        stop_reasons.append("primary loss outside §2 rule 2: " + "; ".join(tradeoff_lines))
    for v in lost:
        stop_reasons.append(
            f"no-loss {v['corpus']}/{v['threads']} wall lower bound {v['wall_lo']:.4f} > 1.00"
        )
    for key, v in cells_out.items():
        if v["corpus"] in GUARDS and v["readable"] and v["wall_lo"] > GUARD_LOWER_MAX:
            stop_reasons.append(
                f"guard {key} wall lower bound {v['wall_lo']:.4f} > {GUARD_LOWER_MAX:.2f}"
            )
        if v["rss_median_ratio"] > RSS_MAX:
            stop_reasons.append(
                f"{key} median peak RSS ratio {v['rss_median_ratio']:.4f} > {RSS_MAX:.2f}"
            )

    inconclusive: list[str] = []
    if not stop_reasons:
        for key, v in unreadable.items():
            limit = GUARD_LOWER_MAX if v["corpus"] in GUARDS else 1.0
            if v["wall_lo"] > limit:
                inconclusive.append(
                    f"unreadable {key} (A/A {v['aa_gm']:.4f} [{v['aa_lo']:.4f}, "
                    f"{v['aa_hi']:.4f}]) has wall lower bound {v['wall_lo']:.4f} > {limit:.2f}"
                )
        for c in (PRIMARY, *NO_LOSS, TEXT):
            if not any(v["corpus"] == c for v in readable.values()):
                inconclusive.append(f"{c}: no readable cell")
    if inconclusive:
        return {
            "verdict": "INCONCLUSIVE",
            "reasons": inconclusive,
            "tradeoff": [tradeoff, *tradeoff_lines],
            "cells": cells_out,
        }

    wiki = [v for v in readable.values() if v["corpus"] == PRIMARY]
    best = min(wiki, key=lambda v: v["wall_hi"]) if wiki else None
    if best is None or not best["wall_hi"] < PRIMARY_UPPER_MAX:
        stop_reasons.append(
            f"no readable Wikidata cell with wall upper bound < {PRIMARY_UPPER_MAX:.2f}"
            + (f" (best wikidata/{best['threads']} {best['wall_hi']:.4f})" if best else "")
        )

    if stop_reasons:
        return {
            "verdict": "STOP",
            "reasons": stop_reasons,
            "tradeoff": [tradeoff, *tradeoff_lines],
            "cells": cells_out,
        }
    return {
        "verdict": "PASS",
        "reasons": [
            f"wikidata/{best['threads']} wall {best['wall_gm']:.4f} [{best['wall_lo']:.4f}, "
            f"{best['wall_hi']:.4f}] < {PRIMARY_UPPER_MAX:.2f}",
            f"§2 rule 2: {tradeoff}",
            f"all readable guard lower bounds <= {GUARD_LOWER_MAX:.2f}; "
            f"all median RSS <= {RSS_MAX:.2f}",
            f"unreadable cells: {sorted(unreadable) or 'none'}",
        ],
        "tradeoff": [tradeoff, *tradeoff_lines],
        "cells": cells_out,
    }


def main(argv: list[str]) -> int:
    """CLI entry point: score a final bundle (or rehearsal JSONL with --samples)."""
    if len(argv) == 2 and argv[0] == "--samples":
        samples = load_samples(argv[1])
        res = summarise(samples)
    elif len(argv) == 1:
        try:
            samples = load_bundle(argv[0])
        except Exception as exc:
            res = {"verdict": "INVALID", "reasons": [str(exc)], "corpora": {}}
        else:
            res = summarise(samples)
    else:
        print(__doc__, file=sys.stderr)
        return 2
    json.dump(res, sys.stdout, indent=2, sort_keys=True)
    print()
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
