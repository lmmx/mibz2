#!/usr/bin/env python3
"""Frozen C6 scorer for u10-one-thread-port-production (ADOPTION.md).

    python3 research/u10-one-thread-port-production/score.py BUNDLE.tar.gz
    python3 research/u10-one-thread-port-production/score.py --samples SAMPLES.jsonl

Verifies the final cooperative bundle through bench/cooperative.py `verify_bundle`,
bench/coop_measure.py `verify_grid`, and the committed plan's `registration_digest` and `roles`,
then applies the frozen stop_test decision rule:

  - INVALID if bundle/grid/hash/plan verification fails, or if any corpus fails the A/A
    (`mibz2/cand`) or stability (`base` IQR/median <= 0.20) validity gate;
  - PASS iff valid AND Wikidata wall 95% CI upper < 0.98 AND no guard (`text`, `runs`,
    `records`, `random`) has wall 95% CI lower > 1.02 AND median peak RSS <= 1.05 on every
    registered corpus;
  - STOP otherwise.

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

RECIPE = "bench-u10-one-thread-adopt-i9"
PRIMARY = "wikidata"
GUARDS = ("text", "runs", "records", "random")
ALL_CORPORA = (PRIMARY, *GUARDS)
EXPECTED_ROUNDS = 24

HASHES = {
    "wikidata": "a8830caee5c511a6",
    "text": "fc777964fd9417b8",
    "runs": "2327458fba6bc7db",
    "records": "077c6c54f38afda7",
    "random": "bb2c86aa2b3fdab2",
}

PRIMARY_UPPER_MAX = 0.98
GUARD_LOWER_MAX = 1.02
RSS_MAX = 1.05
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
) -> dict:
    """Compute per-corpus paired statistics, validity flags, and the frozen verdict."""
    by: dict[str, dict[str, dict[int, dict]]] = {}
    for s in samples:
        if s.get("termination", "success") != "success" or s.get("err"):
            return {
                "verdict": "INVALID",
                "reasons": [
                    f"run error in round {s.get('round')} arm {s.get('arm')}: {s.get('err')}"
                ],
                "corpora": {},
            }
        if s.get("threads") != 1:
            return {
                "verdict": "INVALID",
                "reasons": [f"unexpected thread count {s.get('threads')} (expected 1)"],
                "corpora": {},
            }
        c = stem(s.get("file") or s["corpus"])
        want_hash = HASHES.get(c)
        if want_hash is not None and s.get("hash") != want_hash:
            return {
                "verdict": "INVALID",
                "reasons": [f"{c}: output hash {s.get('hash')} != expected {want_hash}"],
                "corpora": {},
            }
        by.setdefault(c, {}).setdefault(arm_name(s["arm"]), {})[int(s["round"])] = s

    missing = [c for c in expected_corpora if c not in by]
    if missing:
        return {
            "verdict": "INVALID",
            "reasons": [f"missing registered corpora: {missing}"],
            "corpora": {},
        }

    corpora_out: dict[str, dict] = {}
    invalid_reasons: list[str] = []
    stop_reasons: list[str] = []

    for c in expected_corpora:
        arms = by[c]
        for req in ("mibz2", "cand", "base"):
            if req not in arms:
                invalid_reasons.append(f"{c}: missing arm {req}")
        if invalid_reasons:
            continue
        rounds = sorted(set(arms["mibz2"]) & set(arms["cand"]) & set(arms["base"]))
        if len(rounds) < min_rounds:
            invalid_reasons.append(f"{c}: only {len(rounds)} paired rounds (need >= {min_rounds})")
            continue

        wall_ratios = [arms["cand"][r]["wall"] / arms["base"][r]["wall"] for r in rounds]
        cpu_ratios = [arms["cand"][r]["cpu"] / arms["base"][r]["cpu"] for r in rounds]
        aa_ratios = [arms["mibz2"][r]["wall"] / arms["cand"][r]["wall"] for r in rounds]
        rss_ratios = [arms["cand"][r]["rss_kb"] / arms["base"][r]["rss_kb"] for r in rounds]

        wall_ci = coop_decoder.geo_ci(wall_ratios)
        cpu_ci = coop_decoder.geo_ci(cpu_ratios)
        aa_ci = coop_decoder.geo_ci(aa_ratios)
        rss_ci = coop_decoder.geo_ci(rss_ratios)

        base_med_wall = statistics.median(arms["base"][r]["wall"] for r in rounds)
        cand_med_wall = statistics.median(arms["cand"][r]["wall"] for r in rounds)
        base_med_rss = statistics.median(arms["base"][r]["rss_kb"] for r in rounds)
        cand_med_rss = statistics.median(arms["cand"][r]["rss_kb"] for r in rounds)
        rss_med_ratio = cand_med_rss / base_med_rss
        base_iqr = iqr_over_median([arms["base"][r]["wall"] for r in rounds])

        aa_band = 0.03 if c == "runs" else 0.02
        aa_ok = (1.0 - aa_band <= aa_ci[0] <= 1.0 + aa_band) and (aa_ci[1] <= 1.0 <= aa_ci[2])
        stable_ok = base_iqr <= STABILITY_IQR_MAX
        valid = aa_ok and stable_ok

        if not aa_ok:
            invalid_reasons.append(
                f"{c}: A/A mibz2/cand failed ({aa_ci[0]:.4f} [{aa_ci[1]:.4f}, {aa_ci[2]:.4f}], "
                f"band +/-{aa_band:.2f} containing 1.0)"
            )
        if not stable_ok:
            invalid_reasons.append(
                f"{c}: base wall IQR/median {base_iqr:.4f} > {STABILITY_IQR_MAX:.2f}"
            )

        corpora_out[c] = {
            "n": len(rounds),
            "wall_gm": wall_ci[0],
            "wall_lo": wall_ci[1],
            "wall_hi": wall_ci[2],
            "wall_below_one": sum(1 for v in wall_ratios if v < 1.0),
            "cpu_gm": cpu_ci[0],
            "cpu_lo": cpu_ci[1],
            "cpu_hi": cpu_ci[2],
            "rss_median_ratio": rss_med_ratio,
            "rss_gm": rss_ci[0],
            "rss_lo": rss_ci[1],
            "rss_hi": rss_ci[2],
            "aa_gm": aa_ci[0],
            "aa_lo": aa_ci[1],
            "aa_hi": aa_ci[2],
            "base_med_wall": base_med_wall,
            "cand_med_wall": cand_med_wall,
            "base_med_rss_kb": base_med_rss,
            "cand_med_rss_kb": cand_med_rss,
            "base_iqr_over_median": base_iqr,
            "valid": valid,
        }

    if invalid_reasons:
        return {"verdict": "INVALID", "reasons": invalid_reasons, "corpora": corpora_out}

    wiki = corpora_out[PRIMARY]
    if not (wiki["wall_hi"] < PRIMARY_UPPER_MAX):
        stop_reasons.append(
            f"wikidata wall upper bound {wiki['wall_hi']:.4f} >= {PRIMARY_UPPER_MAX:.2f}"
        )
    for g in GUARDS:
        gc = corpora_out[g]
        if gc["wall_lo"] > GUARD_LOWER_MAX:
            stop_reasons.append(
                f"guard {g} wall lower bound {gc['wall_lo']:.4f} > {GUARD_LOWER_MAX:.2f}"
            )
    for c in expected_corpora:
        rc = corpora_out[c]
        if rc["rss_median_ratio"] > RSS_MAX:
            stop_reasons.append(
                f"{c} median peak RSS ratio {rc['rss_median_ratio']:.4f} > {RSS_MAX:.2f}"
            )

    if stop_reasons:
        return {"verdict": "STOP", "reasons": stop_reasons, "corpora": corpora_out}

    return {
        "verdict": "PASS",
        "reasons": [
            f"wikidata wall {wiki['wall_gm']:.4f} [{wiki['wall_lo']:.4f}, {wiki['wall_hi']:.4f}] < 0.98",
            f"all guards lower <= {GUARD_LOWER_MAX:.2f} and all median RSS <= {RSS_MAX:.2f}",
        ],
        "corpora": corpora_out,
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
