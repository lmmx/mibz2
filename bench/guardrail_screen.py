#!/usr/bin/env python3
"""Cheap pre-i9 advisory screening of mibz2's existing secondary-workload guardrails.

Motivation (research/performance-theory-gaps-eval@04288cfa):
- Post-Dec-23 primary Wikidata forecasts were already well-anchored (2.65 pp MAE);
  a major share of preventable i9 waste came from secondary-workload guardrail
  regressions (text, records, pattern, onebyte, runs, 1T) and small-file fixed
  startup overheads.
- Runs the existing paired `examples/ab` harness over the existing pinned repository
  guardrail corpora at non-oversubscribed local VM thread counts (default: 1 and
  max(2, min(4, nproc // 2))) in ~15 seconds.
- Preserves PERFORMANCE-POLICY.md acceptance criteria unchanged:
  * Exact bytes, output byte counts, and clean termination (section 1) are the ONLY
    hard failure (`EXACTNESS_FAIL`, exit code 2).
  * Performance and RSS classifications (`CLEAR`, `WATCH`, `HIGH_RISK`) are STRICTLY
    ADVISORY pre-i9 signals (exit code 0), never a kill switch or queue gate
    (PERFORMANCE-POLICY.md §2: "Never kill a viable idea on an uncalibrated guardrail
    prediction").
  * Explicitly records unmeasured regimes (e.g. high-T i9 L3/SMT contention) so a
    local VM CLEAR is never mistaken for i9 clearance.

Pure standard library. Produces a tamper-evident JSON receipt whose SHA-256 can be
linked from `forecast_receipt.py`'s optional `guardrail_risk.screen_digest` field.
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import math
import os
import pathlib
import platform
import statistics
import subprocess
import sys
import tempfile

SCHEMA = 1
ROOT = pathlib.Path(__file__).resolve().parent.parent

# Existing pinned guardrail corpora already checked into the repository.
GUARDRAIL_CORPORA = {
    "text": {
        "class": "primary_guardrail",
        "path": "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
        "sha256": "ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed",
    },
    "records": {
        "class": "secondary",
        "path": "research/pooled-division/corpora/records.bz2",
        "sha256": "616e54bd727b056d7ff6fedb2a13c9eb411f2c512cca52ac4a419c131b135c2b",
    },
    "random": {
        "class": "secondary",
        "path": "research/pooled-division/corpora/random.bz2",
        "sha256": "69a37c69ea1a77c38127de16424fd6e779b42e264dd964a011141d1505695198",
    },
    "runs": {
        "class": "secondary",
        "path": "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
        "sha256": "24141e111ba46d81122e4186124595690944c27ee40f31cc7c4aca52efd451ec",
    },
    "pattern": {
        "class": "secondary",
        "path": "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2",
        "sha256": "bc2b45e48ffe998c4bd21a1a1aa653e27a96f7db55fafe26a8296d14da4acfd3",
    },
    "onebyte": {
        "class": "secondary",
        "path": "research/composition-probes/middle-workers-open/onebyte.bz2",
        "sha256": "fe83f12dd7b68f263d44f27080c7c21168eaca3ef9c5f54a73a061b262068bb8",
    },
}

EXTENDED_CORPORA = {
    "text-x8": {
        "class": "primary_guardrail",
        "path": "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2",
        "sha256": "7525a06520fb1751073221249067a61d39731ff3200b31445a137cfbb4942de5",
    },
}

# Advisory thresholds aligned with PERFORMANCE-POLICY.md §2 (never modifies acceptance rules).
SMALL_LOSS_MAX = 1.015       # §2 rule 2/3 small-loss delegated envelope
TEXT_HIGH_RISK = 1.05        # §2 rule 2 text cap (outside delegated envelope)
SECONDARY_HIGH_RISK = 1.10   # §2 rule 3 owner-reserved secondary cap
RSS_WATCH_RATIO = 1.10       # §2 rule 4 peak RSS reporting trigger
RSS_HIGH_RISK_MIB = 64.0     # §2 rule 4 absolute peak RSS cap
CPU_WATCH_RATIO = 1.03       # resolved CPU increase even if VM wall jitter hides it
FIXED_MS_WATCH = 0.25        # resolved short-file fixed wall overhead (ms)
SHORT_FILE_MAX_MS = 50.0     # baseline wall ceiling for applying FIXED_MS_WATCH

# Two-sided 95% Student-t critical values for df = 1..30, then selected knots (interpolated).
_T_CRIT_95 = {
    1: 12.70620, 2: 4.30265, 3: 3.18245, 4: 2.77645, 5: 2.57058,
    6: 2.44691, 7: 2.36462, 8: 2.30600, 9: 2.26216, 10: 2.22814,
    11: 2.20099, 12: 2.17881, 13: 2.16037, 14: 2.14479, 15: 2.13145,
    16: 2.11991, 17: 2.10982, 18: 2.10092, 19: 2.09302, 20: 2.08596,
    21: 2.07961, 22: 2.07387, 23: 2.06866, 24: 2.06390, 25: 2.05954,
    26: 2.05553, 27: 2.05183, 28: 2.04841, 29: 2.04523, 30: 2.04227,
    40: 2.02108, 60: 2.00030, 120: 1.97993,
}
_STATUS_ORDER = {"CLEAR": 0, "WATCH": 1, "HIGH_RISK": 2, "EXACTNESS_FAIL": 3}


def t_crit_95(df: int) -> float:
    if df <= 0:
        return float("inf")
    if df in _T_CRIT_95:
        return _T_CRIT_95[df]
    if df > 120:
        return 1.95996 + 2.372 / df
    keys = sorted(_T_CRIT_95)
    for lo, hi in zip(keys, keys[1:]):
        if lo < df < hi:
            w = (1.0 / df - 1.0 / hi) / (1.0 / lo - 1.0 / hi)
            return _T_CRIT_95[hi] + w * (_T_CRIT_95[lo] - _T_CRIT_95[hi])
    return 1.95996


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def screen_digest(receipt: dict) -> str:
    """Tamper-evident canonical SHA-256 of the deterministic assessment and summary fields.

    Excludes only the self-referential `guardrail_risk_summary.screen_digest` field and
    wall-clock run metadata (`elapsed_seconds`, `screened_at_utc`).
    """
    body = {}
    for k, v in receipt.items():
        if k in ("elapsed_seconds", "screened_at_utc"):
            continue
        if k == "guardrail_risk_summary" and isinstance(v, dict):
            body[k] = {sk: sv for sk, sv in v.items() if sk != "screen_digest"}
        else:
            body[k] = v
    return hashlib.sha256(json.dumps(body, sort_keys=True).encode()).hexdigest()


def _valid_num(v) -> bool:
    return isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v)


def paired_ratio_ci(
    cand_vals: list[float],
    base_vals: list[float],
    *,
    allow_zero: bool = False,
) -> dict | None:
    """Paired geometric mean ratio (cand/base) and 95% Student-t CI over log ratios.

    Rejects non-finite, boolean, or negative values. Requires at least 2 positive pairs
    (df >= 1) to form a finite confidence interval; returns None when fewer than 2
    positive pairs exist (e.g., 0-tick CPU on tiny files or single-round data).
    """
    if len(cand_vals) != len(base_vals) or not cand_vals:
        raise ValueError("paired_ratio_ci requires equal non-empty lists")
    logs: list[float] = []
    for c, b in zip(cand_vals, base_vals):
        if not (_valid_num(c) and _valid_num(b)):
            raise ValueError(f"non-finite or non-numeric timing value: cand={c!r}, base={b!r}")
        if c < 0 or b < 0:
            raise ValueError(f"negative timing value: cand={c!r}, base={b!r}")
        if c == 0 or b == 0:
            if not allow_zero:
                raise ValueError(f"zero value not allowed: cand={c!r}, base={b!r}")
            continue
        logs.append(math.log(c / b))
    n = len(logs)
    if n < 2:
        return None
    mean = sum(logs) / n
    var = sum((x - mean) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    half = t_crit_95(n - 1) * se
    return {
        "point": round(math.exp(mean), 6),
        "lo": round(math.exp(mean - half), 6),
        "hi": round(math.exp(mean + half), 6),
        "n": n,
    }


def classify_cell(
    corpus: str,
    corpus_class: str,
    *,
    exact: bool,
    wall: dict | None,
    cpu: dict | None = None,
    rss: dict | None = None,
    base_median_wall_ms: float | None = None,
    paired_delta_wall_ms: float = 0.0,
    delta_rss_mib: float = 0.0,
) -> tuple[str, list[str]]:
    """Classify one screened guardrail cell into CLEAR / WATCH / HIGH_RISK / EXACTNESS_FAIL.

    Strictly advisory for performance/RSS (aligned with PERFORMANCE-POLICY.md §2);
    only exactness (section 1) is a hard failure.
    """
    if not exact:
        return "EXACTNESS_FAIL", [f"{corpus}: output hash/size mismatch, incomplete pairs, or decode error (§1 hard fail)"]

    reasons: list[str] = []
    status = "CLEAR"
    is_text = corpus_class == "primary_guardrail" or corpus in ("text", "text-x8")
    high_bar = TEXT_HIGH_RISK if is_text else SECONDARY_HIGH_RISK

    wall_resolved_loss = wall is not None and wall["lo"] > 1.0
    cpu_corroborated = cpu is not None and cpu["lo"] > 1.0
    short_file = base_median_wall_ms is not None and base_median_wall_ms <= SHORT_FILE_MAX_MS

    if wall_resolved_loss and wall["point"] > high_bar:
        if cpu_corroborated:
            status = "HIGH_RISK"
            reasons.append(
                f"wall {wall['point']:.4f} [{wall['lo']:.4f}, {wall['hi']:.4f}] exceeds "
                f"{high_bar:.2f} ({'text' if is_text else 'secondary'} §2 envelope; "
                f"{paired_delta_wall_ms:+.2f} ms; CPU corroborated)"
            )
        else:
            status = "WATCH"
            cpu_note = (
                f"cpu {cpu['point']:.4f} [{cpu['lo']:.4f}, {cpu['hi']:.4f}]"
                if cpu is not None
                else "cpu unavailable"
            )
            reasons.append(
                f"wall-only spike {wall['point']:.4f} [{wall['lo']:.4f}, {wall['hi']:.4f}] "
                f"exceeds {high_bar:.2f} ({paired_delta_wall_ms:+.2f} ms) without CPU corroboration "
                f"({cpu_note}); check VM jitter vs wait/wakeup stall"
            )
    elif wall_resolved_loss and wall["point"] > SMALL_LOSS_MAX:
        status = "WATCH"
        reasons.append(
            f"wall {wall['point']:.4f} [{wall['lo']:.4f}, {wall['hi']:.4f}] above 1.015 "
            f"small-loss line ({paired_delta_wall_ms:+.2f} ms; within §2 trade-off envelope)"
        )
    elif wall_resolved_loss and short_file and paired_delta_wall_ms >= FIXED_MS_WATCH:
        status = "WATCH"
        reasons.append(
            f"resolved short-file fixed wall overhead {paired_delta_wall_ms:+.2f} ms "
            f"(base {base_median_wall_ms:.2f} ms; wall {wall['point']:.4f} [{wall['lo']:.4f}, {wall['hi']:.4f}])"
        )

    if cpu is not None and cpu["lo"] > 1.0 and cpu["point"] > CPU_WATCH_RATIO:
        if _STATUS_ORDER[status] < _STATUS_ORDER["WATCH"]:
            status = "WATCH"
        reasons.append(
            f"resolved CPU increase {cpu['point']:.4f} [{cpu['lo']:.4f}, {cpu['hi']:.4f}]"
        )

    if rss is not None and rss["lo"] > 1.0 and rss["point"] > RSS_WATCH_RATIO:
        if delta_rss_mib > RSS_HIGH_RISK_MIB:
            status = "HIGH_RISK"
            reasons.append(
                f"peak RSS {rss['point']:.4f} (+{delta_rss_mib:.1f} MiB > {RSS_HIGH_RISK_MIB:.0f} MiB §2 rule 4)"
            )
        else:
            if _STATUS_ORDER[status] < _STATUS_ORDER["WATCH"]:
                status = "WATCH"
            reasons.append(
                f"peak RSS {rss['point']:.4f} (+{delta_rss_mib:.1f} MiB; <= {RSS_HIGH_RISK_MIB:.0f} MiB)"
            )

    return status, reasons


def _row_ok(row: dict) -> bool:
    return (
        not row.get("err")
        and row.get("err_kind") is None
        and row.get("termination", "success") == "success"
    )


def assess_records(
    records: list[dict],
    *,
    cand_arm: str,
    base_arm: str,
    corpus_classes: dict[str, str] | None = None,
    host_info: dict | None = None,
    pins: dict | None = None,
) -> dict:
    """Assess paired `ab run` JSONL records and produce an advisory guardrail screen receipt."""
    if not cand_arm or not base_arm or cand_arm == base_arm:
        raise ValueError(f"cand_arm and base_arm must be distinct non-empty strings (got {cand_arm!r}, {base_arm!r})")

    by_key: dict[tuple[str, int, str], dict[int, dict]] = {}
    corpora_seen: set[str] = set()
    threads_seen: set[int] = set()
    for r in records:
        arm = r.get("arm")
        if arm not in (cand_arm, base_arm):
            continue
        corpus = r.get("corpus") or r.get("file")
        if not corpus:
            raise ValueError("ab record missing 'corpus' field")
        t = int(r["threads"])
        rnd = int(r["round"])
        corpora_seen.add(corpus)
        threads_seen.add(t)
        slot = by_key.setdefault((corpus, t, arm), {})
        if rnd in slot:
            raise ValueError(f"duplicate record for ({corpus!r}, threads={t}, arm={arm!r}, round={rnd})")
        slot[rnd] = r

    classes = dict(corpus_classes or {})
    for name, spec in {**GUARDRAIL_CORPORA, **EXTENDED_CORPORA}.items():
        classes.setdefault(name, spec["class"])

    cells = []
    overall = "CLEAR"
    exactness_ok = True
    flagged_corpora: list[str] = []

    for corpus in sorted(corpora_seen):
        c_class = classes.get(corpus, "secondary")
        for t in sorted(threads_seen):
            c_map = by_key.get((corpus, t, cand_arm), {})
            b_map = by_key.get((corpus, t, base_arm), {})
            if not c_map and not b_map:
                continue
            rounds_c = sorted(c_map)
            rounds_b = sorted(b_map)
            all_c = [c_map[r] for r in rounds_c]
            all_b = [b_map[r] for r in rounds_b]

            c_ok = [r for r in all_c if _row_ok(r)]
            b_ok = [r for r in all_b if _row_ok(r)]
            all_hashed = all(bool(r.get("hash")) for r in c_ok + b_ok)
            hashes_c = {r.get("hash") for r in c_ok if r.get("hash")}
            hashes_b = {r.get("hash") for r in b_ok if r.get("hash")}

            any_out = any(r.get("out") is not None for r in c_ok + b_ok)
            if any_out:
                all_out_present = all(r.get("out") is not None for r in c_ok + b_ok)
                outs_c = {r.get("out") for r in c_ok if r.get("out") is not None}
                outs_b = {r.get("out") for r in b_ok if r.get("out") is not None}
                out_ok = all_out_present and len(outs_c) == 1 and outs_c == outs_b
            else:
                out_ok = True

            paired_complete = rounds_c == rounds_b and len(rounds_c) > 0
            exact = (
                paired_complete
                and len(c_ok) == len(all_c)
                and len(b_ok) == len(all_b)
                and all_hashed
                and len(hashes_c) == 1
                and hashes_c == hashes_b
                and out_ok
            )
            if not exact:
                exactness_ok = False
                cell_status = "EXACTNESS_FAIL"
                reasons = [f"{corpus} {t}T: output hash/size mismatch, incomplete pairs, or decode error (§1 hard fail)"]
                cell = {
                    "corpus": corpus,
                    "corpus_class": c_class,
                    "threads": t,
                    "rounds": min(len(rounds_c), len(rounds_b)),
                    "exact": False,
                    "status": cell_status,
                    "reasons": reasons,
                }
            else:
                c_rows = all_c
                b_rows = all_b
                wall = paired_ratio_ci([r["wall"] for r in c_rows], [r["wall"] for r in b_rows], allow_zero=False)
                cpu = paired_ratio_ci(
                    [r.get("cpu", 0.0) for r in c_rows], [r.get("cpu", 0.0) for r in b_rows], allow_zero=True
                )
                rss = paired_ratio_ci(
                    [float(r.get("rss_kb", 0)) for r in c_rows],
                    [float(r.get("rss_kb", 0)) for r in b_rows],
                    allow_zero=True,
                )
                paired_d_ms = round(
                    statistics.median([(c["wall"] - b["wall"]) * 1000.0 for c, b in zip(c_rows, b_rows)]), 4
                )
                base_med_ms = round(statistics.median([b["wall"] * 1000.0 for b in b_rows]), 4)
                cand_med_ms = round(statistics.median([c["wall"] * 1000.0 for c in c_rows]), 4)
                d_rss_mib = round(
                    (
                        statistics.median([c.get("rss_kb", 0) for c in c_rows])
                        - statistics.median([b.get("rss_kb", 0) for b in b_rows])
                    )
                    / 1024.0,
                    3,
                )
                cell_status, reasons = classify_cell(
                    corpus,
                    c_class,
                    exact=True,
                    wall=wall,
                    cpu=cpu,
                    rss=rss,
                    base_median_wall_ms=base_med_ms,
                    paired_delta_wall_ms=paired_d_ms,
                    delta_rss_mib=d_rss_mib,
                )
                cell = {
                    "corpus": corpus,
                    "corpus_class": c_class,
                    "threads": t,
                    "rounds": len(c_rows),
                    "exact": True,
                    "base_median_wall_ms": base_med_ms,
                    "cand_median_wall_ms": cand_med_ms,
                    "paired_delta_wall_ms": paired_d_ms,
                    "delta_rss_mib": d_rss_mib,
                    "wall": wall,
                    "cpu": cpu,
                    "rss": rss,
                    "status": cell_status,
                    "reasons": reasons,
                }
            cells.append(cell)
            if _STATUS_ORDER[cell_status] > _STATUS_ORDER[overall]:
                overall = cell_status
            if cell_status in ("WATCH", "HIGH_RISK", "EXACTNESS_FAIL") and corpus not in flagged_corpora:
                flagged_corpora.append(corpus)

    if not cells:
        raise ValueError(f"no paired records found for arms {cand_arm!r} vs {base_arm!r}")

    max_t = max(threads_seen) if threads_seen else 0
    unmeasured = []
    if max_t < 8:
        host_note = f" on a {host_info['cpus']}-CPU host" if isinstance(host_info, dict) and host_info.get("cpus") else ""
        unmeasured.append(
            f"threads > {max_t}: high-thread i9 L3/SMT/memory-bandwidth contention and crossover cliffs "
            f"are not visible{host_note}"
        )
    if "text-x8" not in corpora_seen:
        unmeasured.append("text-x8 not screened (use --include-text-x8 for fallback-path changes)")

    risk_level = {"CLEAR": "low", "WATCH": "medium", "HIGH_RISK": "high", "EXACTNESS_FAIL": "high"}[overall]
    receipt = {
        "schema": SCHEMA,
        "advisory_only": True,
        "exactness_ok": exactness_ok,
        "status": overall,
        "cand_arm": cand_arm,
        "base_arm": base_arm,
        "host": host_info,
        "pins": pins,
        "threads_screened": sorted(threads_seen),
        "corpora_screened": sorted(corpora_seen),
        "cells": cells,
        "unmeasured_regimes": unmeasured,
        "guardrail_risk_summary": {
            "level": risk_level,
            "corpora": flagged_corpora,
            "note": f"Pre-i9 local guardrail screen ({overall}; advisory only, exactness_ok={exactness_ok}).",
        },
    }
    receipt["guardrail_risk_summary"]["screen_digest"] = screen_digest(receipt)
    return receipt


def format_markdown(receipt: dict) -> str:
    host = receipt.get("host")
    host_s = str(host["cpus"]) if isinstance(host, dict) and host.get("cpus") else "offline"
    lines = [
        f"## Pre-i9 Secondary-Workload Guardrail Screen: `{receipt['status']}`",
        "",
        f"- **Mode:** advisory pre-i9 screen only (`exactness_ok={receipt['exactness_ok']}`; does not alter PERFORMANCE-POLICY acceptance criteria or queue order)",
        f"- **Arms:** `{receipt['cand_arm']}` vs `{receipt['base_arm']}` | **Host CPUs:** {host_s} | **Threads:** {receipt['threads_screened']}",
        "",
        "| Corpus | Class | Threads | Rounds | Wall ratio [95% CI] | Delta ms | CPU ratio [95% CI] | RSS ratio (MiB) | Status |",
        "|---|---|---:|---:|---|---:|---|---|---|",
    ]
    for c in receipt["cells"]:
        if not c["exact"]:
            lines.append(
                f"| `{c['corpus']}` | {c['corpus_class']} | {c['threads']} | {c['rounds']} | — | — | — | — | **EXACTNESS_FAIL** |"
            )
            continue
        w, cp, rs = c["wall"], c["cpu"], c["rss"]
        w_s = f"{w['point']:.4f} [{w['lo']:.4f}, {w['hi']:.4f}]" if w else "— (n<2)"
        cp_s = f"{cp['point']:.4f} [{cp['lo']:.4f}, {cp['hi']:.4f}]" if cp else "—"
        rs_s = f"{rs['point']:.4f} ({c['delta_rss_mib']:+.2f})" if rs else "—"
        lines.append(
            f"| `{c['corpus']}` | {c['corpus_class']} | {c['threads']} | {c['rounds']} | "
            f"{w_s} | {c['paired_delta_wall_ms']:+.2f} | "
            f"{cp_s} | {rs_s} | `{c['status']}` |"
        )
    if receipt["unmeasured_regimes"]:
        lines.append("")
        lines.append("**Unmeasured regimes (not cleared by this local screen):**")
        for u in receipt["unmeasured_regimes"]:
            lines.append(f"- {u}")
    return "\n".join(lines) + "\n"


def resolve_corpora(
    repo_root: pathlib.Path,
    selected: list[str] | None = None,
    include_text_x8: bool = False,
) -> dict[str, pathlib.Path]:
    catalog = dict(GUARDRAIL_CORPORA)
    if include_text_x8:
        catalog.update(EXTENDED_CORPORA)
    names = selected if selected else list(catalog.keys())
    resolved: dict[str, pathlib.Path] = {}
    for name in names:
        if name not in catalog:
            raise ValueError(f"unknown guardrail corpus {name!r}; known: {sorted(catalog)}")
        spec = catalog[name]
        path = repo_root / spec["path"]
        if not path.is_file():
            raise FileNotFoundError(f"missing guardrail corpus {path}")
        actual = sha256_file(path)
        if actual != spec["sha256"]:
            raise ValueError(f"digest mismatch for {path}: got {actual}, want {spec['sha256']}")
        resolved[name] = path
    return resolved


def run_ab_screen(
    *,
    ab_bin: pathlib.Path,
    cand_arm: str,
    base_arm: str,
    threads: list[int],
    rounds: int,
    corpora: dict[str, pathlib.Path],
    settle: int = 0,
    unpinned: bool = False,
) -> list[dict]:
    """Run `examples/ab run` over pinned guardrail corpora and return parsed JSONL records."""
    with tempfile.TemporaryDirectory(prefix="guardrail-screen-") as td:
        out_jsonl = pathlib.Path(td) / "runs.jsonl"
        cmd = [
            str(ab_bin),
            "run",
            str(out_jsonl),
            "--arms",
            f"{cand_arm},{base_arm}",
            "--threads",
            ",".join(str(t) for t in threads),
            "--rounds",
            str(rounds),
            "--settle",
            str(settle),
        ]
        if unpinned:
            cmd.append("--unpinned")
        cmd.extend(str(p) for p in corpora.values())
        proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
        if proc.returncode != 0:
            raise RuntimeError(f"ab run failed (exit {proc.returncode}): {proc.stderr.strip()}")
        return [json.loads(line) for line in out_jsonl.read_text().splitlines() if line.strip()]


def _cli(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(
        description="Cheap pre-i9 advisory screen of existing secondary-workload guardrails."
    )
    sub = ap.add_subparsers(dest="cmd", required=True)

    p_run = sub.add_parser("run", help="Run paired ab screen on pinned guardrail corpora.")
    p_run.add_argument("--ab", default=str(ROOT / "target" / "release" / "examples" / "ab"), help="Path to examples/ab binary.")
    p_run.add_argument("--cand", required=True, help="Candidate arm spec (e.g. mibz2 or mibz2-whole).")
    p_run.add_argument("--base", required=True, help="Baseline arm spec (e.g. mibz2@base/ab).")
    p_run.add_argument("--cand-sha", default=None, help="Optional candidate commit SHA to record in receipt pins.")
    p_run.add_argument("--base-sha", default=None, help="Optional baseline commit SHA to record in receipt pins.")
    p_run.add_argument("--threads", default=None, help="Comma-separated threads (default: 1,max(2,min(4,cpus//2))).")
    p_run.add_argument("--rounds", type=int, default=12, help="Paired rounds per corpus/thread (default: 12).")
    p_run.add_argument("--corpora", default=None, help="Comma-separated guardrail subset (default: all 6 pinned).")
    p_run.add_argument("--include-text-x8", action="store_true", help="Also screen text-x8.bz2.")
    p_run.add_argument("--settle", type=int, default=0, help="ab --settle seconds (default: 0).")
    p_run.add_argument("--unpinned", action="store_true", help="Pass --unpinned to ab run.")
    p_run.add_argument("--out", help="Write JSON receipt to path.")
    p_run.add_argument("--md", help="Write Markdown summary to path.")
    p_run.add_argument("--repo", default=str(ROOT), help="Repository root containing pinned corpora.")

    p_score = sub.add_parser("score", help="Score an existing ab run JSONL file offline.")
    p_score.add_argument("jsonl", help="Path to ab run JSONL output.")
    p_score.add_argument("--cand", required=True, help="Candidate arm name.")
    p_score.add_argument("--base", required=True, help="Baseline arm name.")
    p_score.add_argument("--out", help="Write JSON receipt to path.")
    p_score.add_argument("--md", help="Write Markdown summary to path.")

    args = ap.parse_args(argv)
    if args.cmd == "run":
        cpus = os.cpu_count() or 1
        default_multi = max(2, min(4, cpus // 2)) if cpus >= 4 else cpus
        threads = (
            [int(x) for x in args.threads.split(",") if x.strip()]
            if args.threads
            else ([1] if cpus == 1 else sorted({1, default_multi}))
        )
        selected = [x.strip() for x in args.corpora.split(",") if x.strip()] if args.corpora else None
        repo_path = pathlib.Path(args.repo)
        corpora = resolve_corpora(repo_path, selected=selected, include_text_x8=args.include_text_x8)
        catalog = {**GUARDRAIL_CORPORA, **EXTENDED_CORPORA}
        pins = {
            "candidate_sha": args.cand_sha,
            "baseline_sha": args.base_sha,
            "corpora": {
                name: {"path": catalog[name]["path"], "sha256": catalog[name]["sha256"]}
                for name in sorted(corpora)
            },
        }
        t0 = dt.datetime.now(dt.timezone.utc)
        records = run_ab_screen(
            ab_bin=pathlib.Path(args.ab),
            cand_arm=args.cand,
            base_arm=args.base,
            threads=threads,
            rounds=args.rounds,
            corpora=corpora,
            settle=args.settle,
            unpinned=args.unpinned,
        )
        elapsed_s = round((dt.datetime.now(dt.timezone.utc) - t0).total_seconds(), 2)
        receipt = assess_records(
            records,
            cand_arm=args.cand,
            base_arm=args.base,
            host_info={"cpus": cpus, "machine": platform.machine(), "system": platform.system()},
            pins=pins,
        )
        receipt["elapsed_seconds"] = elapsed_s
        receipt["screened_at_utc"] = t0.strftime("%Y-%m-%dT%H:%M:%SZ")
    else:
        records = [json.loads(l) for l in pathlib.Path(args.jsonl).read_text().splitlines() if l.strip()]
        receipt = assess_records(records, cand_arm=args.cand, base_arm=args.base)

    md = format_markdown(receipt)
    if args.out:
        pathlib.Path(args.out).write_text(json.dumps(receipt, indent=2) + "\n")
    if args.md:
        pathlib.Path(args.md).write_text(md)
    sys.stdout.write(md)
    # Exit non-zero ONLY on hard section-1 exactness failures; WATCH/HIGH_RISK remain advisory (exit 0).
    return 0 if receipt["exactness_ok"] else 2


if __name__ == "__main__":
    raise SystemExit(_cli())
