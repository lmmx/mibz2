#!/usr/bin/env python3
"""Frozen C6 physical i9 full-guard adoption benchmark for the composed `mtf-fold` (`d321fef8`)
+ `F8` (`4fe4f865`) + `bitmap_prescan_bmi2` stack (`--features mtf-fold`).

Registration: docs/journal/2026-11-28-mtf-fold-f8-i9/registration.md

Usage:
    python3 bench/mtf_fold_i9.py run OUT_DIR [--smoke] [--rounds N] [--settle S]
    python3 bench/mtf_fold_i9.py score OUT_DIR
"""

from __future__ import annotations

import argparse
import json
import math
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile
from typing import Any

BENCH_DIR = Path(__file__).resolve().parent
if str(BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(BENCH_DIR))

from forward_adopt import (  # noqa: E402
    GUARD_CORPORA,
    InvalidRun,
    _extract_cpr,
    arm_for_threads,
    bootstrap_median_ci,
    canonical_arm,
    check_host_i9,
    output,
    position_stratified_ci,
    prepare_inputs,
    run_ab_group,
    sha256_file,
    verify_parity,
)
from mtf_fold import paired_ratio_ci  # noqa: E402

ROOT = BENCH_DIR.parent
REGISTRATION = ROOT / "docs/journal/2026-11-28-mtf-fold-f8-i9/registration.md"

BASE_FEATURES = ""
CAND_FEATURES = "mtf-fold"
WIKIDATA_COUNTS = (1, 6, 8, 10)
GUARD_COUNTS = (1, 8)
PRIMARY_CORPORA = ("wikidata", "text")
ROUNDS = 16
SETTLE_S = "2"
PRESPIN_MS = 100
MAX_BUSY = "1.5"
BOOT_SAMPLES = 10_000
BOOT_SEED = 1341

CELLS = tuple(("wikidata", k) for k in WIKIDATA_COUNTS) + tuple(
    (name, k) for name in GUARD_CORPORA for k in GUARD_COUNTS
)

# Frozen C6 adoption thresholds (docs/journal/2026-11-28-mtf-fold-f8-i9/registration.md §3)
WIKIDATA_1_WALL_HI_MAX = 0.965
PRIMARY_WALL_LO_MAX = 1.000
GUARD_WALL_MAX = 1.020
WIKIDATA_RSS_MAX = 1.020
GUARD_RSS_MAX = 1.030

RUSTFLAGS_ENV_VARS = ("RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")
PROFILE_RELEASE_PREFIX = "CARGO_PROFILE_RELEASE_"


def _sanitize_json(obj: Any) -> Any:
    """Recursively replace non-finite floats (NaN/Inf/-Inf) with None before strict JSON writes."""
    if isinstance(obj, float):
        return obj if math.isfinite(obj) else None
    if isinstance(obj, dict):
        return {k: _sanitize_json(v) for k, v in obj.items()}
    if isinstance(obj, list):
        return [_sanitize_json(v) for v in obj]
    if isinstance(obj, tuple):
        return [_sanitize_json(v) for v in obj]
    return obj


def save(path: Path, obj: Any) -> None:
    path.write_text(
        json.dumps(_sanitize_json(obj), indent=2, allow_nan=False) + "\n",
        encoding="utf-8",
    )


def _is_blocked_build_env(key: str) -> bool:
    return key in RUSTFLAGS_ENV_VARS or key.startswith(PROFILE_RELEASE_PREFIX)


def check_baseline_env(env: dict[str, str] | None = None) -> None:
    """Enforce baseline x86-64 codegen with no RUSTFLAGS or CARGO_PROFILE_RELEASE_* overrides."""
    cur = os.environ if env is None else env
    for var in sorted(cur):
        if _is_blocked_build_env(var):
            val = cur.get(var, "").strip()
            if val:
                raise InvalidRun(
                    f"non-empty {var}={val!r}; registered adoption run requires baseline codegen"
                )


def check_no_quota(facts: dict[str, Any]) -> None:
    """VOID under a CPU quota; supports both scalar and dict `ab env --facts/1` shapes."""
    if "cpu_quota" not in facts:
        raise InvalidRun("registered run requires cpu_quota in env-facts.json")
    quota = facts["cpu_quota"]
    if quota is None:
        return
    if isinstance(quota, dict) and quota.get("state") == "unlimited" and quota.get("cpus") is None:
        return
    raise InvalidRun(f"registered run requires no CPU quota; cgroup quota is {quota!r}")


def build_arms(
    out: Path,
    tmp: Path,
    *,
    root: Path = ROOT,
    base_features: str = BASE_FEATURES,
    cand_features: str = CAND_FEATURES,
    prebuilt_base: Path | None = None,
    prebuilt_cand: Path | None = None,
    prebuilt_windows: Path | None = None,
) -> tuple[dict[str, Path], dict[str, Any]]:
    """Build base and cand `ab` binaries into isolated CARGO_TARGET_DIRs with distinct-binary guard."""
    clean_env = {k: v for k, v in os.environ.items() if not _is_blocked_build_env(k)}
    bins: dict[str, Path] = {}

    if prebuilt_base is not None:
        bins["base_ab"] = Path(prebuilt_base).resolve()
    else:
        t_base = tmp / "target-base"
        cmd = ["cargo", "build", "--release", "--locked", "--example", "ab"]
        if prebuilt_windows is None:
            cmd.extend(["--example", "windows"])
        if base_features:
            cmd.extend(["--features", base_features])
        subprocess.run(
            cmd,
            cwd=root,
            check=True,
            env={**clean_env, "CARGO_TARGET_DIR": str(t_base)},
        )
        dst_ab = tmp / "base-ab"
        shutil.copy2(t_base / "release/examples/ab", dst_ab)
        bins["base_ab"] = dst_ab
        if prebuilt_windows is None:
            dst_win = tmp / "base-windows"
            shutil.copy2(t_base / "release/examples/windows", dst_win)
            bins["windows"] = dst_win

    if prebuilt_windows is not None:
        bins["windows"] = Path(prebuilt_windows).resolve()

    if prebuilt_cand is not None:
        bins["cand_ab"] = Path(prebuilt_cand).resolve()
    else:
        t_cand = tmp / "target-cand"
        cmd = ["cargo", "build", "--release", "--locked", "--example", "ab"]
        if cand_features:
            cmd.extend(["--features", cand_features])
        subprocess.run(
            cmd,
            cwd=root,
            check=True,
            env={**clean_env, "CARGO_TARGET_DIR": str(t_cand)},
        )
        dst_cand = tmp / "cand-ab"
        shutil.copy2(t_cand / "release/examples/ab", dst_cand)
        bins["cand_ab"] = dst_cand

    base_sha = sha256_file(bins["base_ab"])
    cand_sha = sha256_file(bins["cand_ab"])
    distinct = base_sha != cand_sha
    meta: dict[str, Any] = {
        "base": {
            "path": str(bins["base_ab"]),
            "features": base_features or "default",
            "sha256": base_sha,
        },
        "cand": {
            "path": str(bins["cand_ab"]),
            "features": cand_features or "default",
            "sha256": cand_sha,
        },
        "distinct_binaries": distinct,
    }
    if "windows" in bins:
        meta["windows"] = {"path": str(bins["windows"]), "sha256": sha256_file(bins["windows"])}
    save(out / "binaries.json", meta)
    if not distinct:
        raise InvalidRun(
            f"VOID: base and cand ab binaries have identical SHA-256 ({base_sha}); "
            "feature flag did not differentiate the candidate build"
        )
    return bins, meta


def score(
    rows: list[dict[str, Any]],
    refs: dict[str, dict[str, Any]],
    *,
    cand_exe: Path | str | None = None,
    rounds: int = ROUNDS,
    wikidata_counts: tuple[int, ...] = WIKIDATA_COUNTS,
    guard_corpora: tuple[str, ...] = GUARD_CORPORA,
    guard_counts: tuple[int, ...] = GUARD_COUNTS,
    distinct_binaries: bool = True,
    host_ok: bool = True,
) -> dict[str, Any]:
    """Validate every row and compute the frozen C6 ADOPT / DO NOT ADOPT / VOID verdict."""
    expected_cells = tuple(("wikidata", k) for k in wikidata_counts) + tuple(
        (name, k) for name in guard_corpora for k in guard_counts
    )
    expected_set = set(expected_cells)
    void_reasons: list[str] = []

    if not host_ok:
        void_reasons.append("host is not an unrestricted i9-10900K")
    if not distinct_binaries:
        void_reasons.append("base and cand binaries have identical SHA-256")
    if rounds < 2:
        void_reasons.append(f"need >= 2 paired rounds for t-CI, got {rounds}")

    by_key: dict[tuple[str, int, int, str], dict[str, Any]] = {}
    order: dict[tuple[str, int, int], list[str]] = {}

    for idx, row in enumerate(rows):
        corpus = str(row.get("corpus") or Path(str(row.get("file", ""))).stem)
        try:
            k = int(row["threads"])
            r = int(row["round"])
            arm = canonical_arm(str(row["arm"]), cand_exe=cand_exe)
        except (KeyError, TypeError, ValueError, InvalidRun) as exc:
            void_reasons.append(f"row {idx}: invalid metadata ({exc})")
            continue
        if (corpus, k) not in expected_set:
            void_reasons.append(f"row {idx}: unexpected cell ({corpus}, {k})")
            continue
        if not 0 <= r < rounds:
            void_reasons.append(f"row {idx}: round {r} out of range 0..{rounds}")
            continue
        key = (corpus, k, r, arm)
        if key in by_key:
            void_reasons.append(f"duplicate sample for {key}")
            continue

        ref = refs.get(corpus)
        if ref is None:
            void_reasons.append(f"missing reference for corpus {corpus}")
            continue
        if row.get("err") not in (None, ""):
            void_reasons.append(f"decoder error on {key}: {row.get('err')}")
        if row.get("out") != ref.get("out"):
            void_reasons.append(
                f"output size mismatch on {key}: {row.get('out')} != {ref.get('out')}"
            )
        if "hash" in ref and row.get("hash") != ref["hash"]:
            void_reasons.append(f"64-bit hash mismatch on {key}")
        for field in ("wall", "rss_kb"):
            val = row.get(field)
            if not (isinstance(val, (int, float)) and math.isfinite(val) and val > 0):
                void_reasons.append(f"invalid {field} on {key}: {val!r}")

        by_key[key] = row
        order.setdefault((corpus, k, r), []).append(arm)

    expected_n = len(expected_cells) * rounds * 2
    if len(by_key) != expected_n:
        void_reasons.append(f"incomplete grid: got {len(by_key)} valid rows, expected {expected_n}")

    if void_reasons:
        return {
            "verdict": "VOID",
            "reason": "; ".join(void_reasons[:5]),
            "void_reasons": void_reasons,
            "clauses": {},
            "cells": {},
        }

    cells: dict[str, dict[str, Any]] = {}
    for corpus, k in expected_cells:
        pairs = [
            (by_key[corpus, k, r, "base"], by_key[corpus, k, r, "cand"]) for r in range(rounds)
        ]
        bw = [float(b["wall"]) for b, _ in pairs]
        cw = [float(c["wall"]) for _, c in pairs]
        br = [float(b["rss_kb"]) for b, _ in pairs]
        cr = [float(c["rss_kb"]) for _, c in pairs]

        t_ratio, t_lo, t_hi = paired_ratio_ci(cw, bw)
        if not all(math.isfinite(x) and x > 0 for x in (t_ratio, t_lo, t_hi)):
            return {
                "verdict": "VOID",
                "reason": f"undefined wall confidence interval at {corpus}/{k}",
                "void_reasons": [f"undefined wall confidence interval at {corpus}/{k}"],
                "clauses": {},
                "cells": cells,
            }

        wall_ratios = [c / b for b, c in zip(bw, cw, strict=True)]
        rss_ratios = [c / b for b, c in zip(br, cr, strict=True)]
        med, blo, bhi = bootstrap_median_ci(wall_ratios, n_boot=BOOT_SAMPLES, seed=BOOT_SEED)
        rss_med = statistics.median(rss_ratios)
        if not all(math.isfinite(x) and x > 0 for x in (med, blo, bhi, rss_med)):
            return {
                "verdict": "VOID",
                "reason": f"non-finite median/RSS stats at {corpus}/{k}",
                "void_reasons": [f"non-finite median/RSS stats at {corpus}/{k}"],
                "clauses": {},
                "cells": cells,
            }

        by_pos: dict[int, list[tuple[float, float]]] = {0: [], 1: []}
        for r, (b_val, c_val) in enumerate(zip(bw, cw, strict=True)):
            seq = order.get((corpus, k, r), [])
            pos = 1 if len(seq) == 2 and seq[1] == "cand" else 0
            by_pos[pos].append((b_val, c_val))

        cpr_pairs = [
            (bc, cc)
            for b, c in pairs
            if (bc := _extract_cpr(b)) is not None and (cc := _extract_cpr(c)) is not None
        ]
        cpr_ratio = statistics.median([cc / bc for bc, cc in cpr_pairs]) if cpr_pairs else None

        cells[f"{corpus}/{k}"] = {
            "corpus": corpus,
            "threads": k,
            "arm": arm_for_threads(k),
            "class": "primary" if corpus in PRIMARY_CORPORA else "secondary",
            "wall_base_median_s": statistics.median(bw),
            "wall_cand_median_s": statistics.median(cw),
            "t_ratio": t_ratio,
            "t_ci95": [t_lo, t_hi],
            "paired_median": med,
            "boot_ci95": [blo, bhi],
            "faster_rounds": sum(1 for r_val in wall_ratios if r_val < 1.0),
            "rounds": rounds,
            "position_stratified": position_stratified_ci(by_pos),
            "rss_base_median_kib": statistics.median(br),
            "rss_cand_median_kib": statistics.median(cr),
            "rss_ratio": rss_med,
            "cpr_ratio": cpr_ratio,
        }

    # Frozen C6 decision clauses (registration §3)
    w1_ok = "wikidata/1" in cells and cells["wikidata/1"]["t_ci95"][1] <= WIKIDATA_1_WALL_HI_MAX
    primary_cells = [c for c in cells.values() if c["corpus"] in PRIMARY_CORPORA]
    primary_no_reg = all(c["t_ci95"][0] <= PRIMARY_WALL_LO_MAX for c in primary_cells)
    guard_cells = [c for c in cells.values() if c["corpus"] in guard_corpora]
    guards_no_reg = all(
        c["t_ci95"][0] <= GUARD_WALL_MAX and c["paired_median"] <= GUARD_WALL_MAX
        for c in guard_cells
    )
    wikidata_rss_ok = all(
        c["rss_ratio"] <= WIKIDATA_RSS_MAX for c in cells.values() if c["corpus"] == "wikidata"
    )
    guards_rss_ok = all(c["rss_ratio"] <= GUARD_RSS_MAX for c in guard_cells)

    clauses = {
        "exactness_ok": True,
        "distinct_binaries": distinct_binaries,
        "wikidata_1_hi_le_0.965": w1_ok,
        "primary_no_regression": primary_no_reg,
        "guards_no_regression": guards_no_reg,
        "wikidata_rss_ok": wikidata_rss_ok,
        "guards_rss_ok": guards_rss_ok,
    }
    failed = [name for name, ok in clauses.items() if not ok]
    verdict = "ADOPT" if not failed else "DO NOT ADOPT"
    reason = (
        "all frozen C6 clauses passed" if not failed else "failed clauses: " + ", ".join(failed)
    )
    return {
        "verdict": verdict,
        "reason": reason,
        "clauses": clauses,
        "cells": cells,
    }


def format_summary(summary: dict[str, Any]) -> str:
    lines = [f"{summary['verdict']}: {summary['reason']}"]
    for name, c in summary.get("cells", {}).items():
        lo, hi = c["t_ci95"]
        cpr = f"{c['cpr_ratio']:.4f}" if c.get("cpr_ratio") is not None else "n/a"
        lines.append(
            f"{name:<12s} {c['class']:<9s} base={c['wall_base_median_s']:.4f}s "
            f"cand={c['wall_cand_median_s']:.4f}s "
            f"ratio={c['t_ratio']:.4f} [{lo:.4f}, {hi:.4f}] "
            f"med={c['paired_median']:.4f} rss={c['rss_ratio']:.4f}x cpr={cpr}"
        )
    return "\n".join(lines) + "\n"


def _apply_registered_guard(
    summary: dict[str, Any],
    *,
    registered: bool,
    smoke: bool,
) -> dict[str, Any]:
    if registered or summary["verdict"] == "VOID":
        return {**summary, "registered": registered, "smoke_ok": False}
    diag = summary["verdict"]
    return {
        **summary,
        "verdict": "VOID",
        "registered": False,
        "smoke_ok": bool(smoke),
        "diagnostic_verdict": diag,
        "reason": (
            "not the registered run (smoke, non-i9 host or overridden parameters); "
            f"diagnostic only ({diag}): {summary['reason']}"
        ),
    }


def run_adoption(
    out: Path,
    *,
    smoke: bool = False,
    allow_any_host: bool = False,
    rounds: int | None = None,
    settle_s: str | None = None,
    prespin_ms: int | None = None,
    base_features: str = BASE_FEATURES,
    cand_features: str = CAND_FEATURES,
    prebuilt_base: Path | None = None,
    prebuilt_cand: Path | None = None,
    prebuilt_windows: Path | None = None,
) -> dict[str, Any]:
    out = Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)

    check_baseline_env()

    strict_i9 = not smoke and not allow_any_host
    if strict_i9 and output("git", "status", "--porcelain", "--untracked-files=no", cwd=ROOT):
        raise InvalidRun("registered adoption run requires a clean git checkout")

    toolchain = output("rustc", "-Vv")
    if strict_i9 and not toolchain.startswith("rustc 1.99.1 "):
        raise InvalidRun(
            f"registered toolchain requires Rust 1.99.1, got: {toolchain.splitlines()[0]}"
        )
    (out / "toolchain.txt").write_text(toolchain + "\n", encoding="utf-8")
    shutil.copyfile(REGISTRATION, out / "registration.md")

    host = check_host_i9(out, require_i9=strict_i9)
    eff_rounds = rounds if rounds is not None else (2 if smoke else ROUNDS)
    eff_settle = settle_s if settle_s is not None else ("0" if smoke else SETTLE_S)
    eff_prespin = prespin_ms if prespin_ms is not None else (0 if smoke else PRESPIN_MS)
    eff_w_counts = (1, 2) if smoke else WIKIDATA_COUNTS
    eff_g_counts = (1, 2) if smoke else GUARD_COUNTS
    eff_guards = ("text", "runs") if smoke else GUARD_CORPORA
    eff_cells = tuple(("wikidata", k) for k in eff_w_counts) + tuple(
        (n, k) for n in eff_guards for k in eff_g_counts
    )
    use_ms = not smoke

    registered = (
        strict_i9
        and not smoke
        and eff_rounds == ROUNDS
        and str(eff_settle) == SETTLE_S
        and eff_prespin == PRESPIN_MS
        and eff_w_counts == WIKIDATA_COUNTS
        and eff_guards == GUARD_CORPORA
        and eff_g_counts == GUARD_COUNTS
        and base_features == BASE_FEATURES
        and cand_features == CAND_FEATURES
    )

    save(
        out / "provenance.json",
        {
            "head": output("git", "rev-parse", "HEAD", cwd=ROOT),
            "smoke": smoke,
            "strict_i9": strict_i9,
            "registered": registered,
            "rounds": eff_rounds,
            "settle_s": str(eff_settle),
            "prespin_ms": eff_prespin,
            "max_busy": MAX_BUSY,
            "base_features": base_features,
            "cand_features": cand_features,
            "wikidata_counts": list(eff_w_counts),
            "guard_corpora": list(eff_guards),
            "guard_counts": list(eff_g_counts),
        },
    )

    with tempfile.TemporaryDirectory(prefix="mtf-fold-i9-", dir=out.parent) as td:
        tmp = Path(td)
        bins, bin_meta = build_arms(
            out,
            tmp,
            root=ROOT,
            base_features=base_features,
            cand_features=cand_features,
            prebuilt_base=prebuilt_base,
            prebuilt_cand=prebuilt_cand,
            prebuilt_windows=prebuilt_windows,
        )
        facts_txt = output(str(bins["base_ab"]), "env", "--facts")
        (out / "env-facts.json").write_text(facts_txt + "\n", encoding="utf-8")
        check_no_quota(json.loads(facts_txt))

        files, refs = prepare_inputs(
            out, tmp, bins, root=ROOT, smoke=smoke, guard_corpora=eff_guards
        )
        verify_parity(out, bins, files, refs, cells=eff_cells)

        pin_cpu = int(host["pin_cpu"])
        all_rows: list[dict[str, Any]] = []
        w_1t = tuple(k for k in eff_w_counts if k == 1)
        w_mt = tuple(k for k in eff_w_counts if k > 1)
        g_1t = tuple(k for k in eff_g_counts if k == 1)
        g_mt = tuple(k for k in eff_g_counts if k > 1)

        for label, arm_name, counts, paths in (
            ("wikidata_1t", "mibz2-workers-lazy", w_1t, [files["wikidata"]]),
            ("wikidata_mt", "mibz2", w_mt, [files["wikidata"]]),
            ("guards_1t", "mibz2-workers-lazy", g_1t, [files[n] for n in eff_guards]),
            ("guards_mt", "mibz2", g_mt, [files[n] for n in eff_guards]),
        ):
            if counts:
                all_rows.extend(
                    run_ab_group(
                        bins["base_ab"],
                        bins["cand_ab"],
                        out / f"{label}.jsonl",
                        arm_name=arm_name,
                        counts=counts,
                        corpus_paths=paths,
                        rounds=eff_rounds,
                        pin_cpu=pin_cpu,
                        prespin_ms=eff_prespin,
                        settle_s=str(eff_settle),
                        max_busy=MAX_BUSY,
                        machine_state=use_ms,
                    )
                )

        with (out / "runs.jsonl").open("w", encoding="utf-8") as fh:
            for row in all_rows:
                fh.write(json.dumps(_sanitize_json(row), allow_nan=False) + "\n")

        summary = score(
            all_rows,
            refs,
            cand_exe=bins["cand_ab"],
            rounds=eff_rounds,
            wikidata_counts=eff_w_counts,
            guard_corpora=eff_guards,
            guard_counts=eff_g_counts,
            distinct_binaries=bin_meta["distinct_binaries"],
            host_ok=True,
        )
        summary = _apply_registered_guard(summary, registered=registered, smoke=smoke)

    save(out / "summary.json", summary)
    txt = format_summary(summary)
    (out / "summary.txt").write_text(txt, encoding="utf-8")
    (out / "outcome.txt").write_text(
        f"{summary['verdict']}: {summary['reason']}\n", encoding="utf-8"
    )
    print(txt, end="")
    return summary


def score_dir(out: Path) -> dict[str, Any]:
    """Re-score an archived run directory cleanly from its JSON/JSONL artifacts."""
    out = Path(out).resolve()
    prov = json.loads((out / "provenance.json").read_text(encoding="utf-8"))
    bins = json.loads((out / "binaries.json").read_text(encoding="utf-8"))
    refs = json.loads((out / "inputs.json").read_text(encoding="utf-8"))
    parity_path = out / "parity.jsonl"
    if parity_path.exists():
        for line in parity_path.read_text(encoding="utf-8").splitlines():
            if line.strip():
                rec = json.loads(line)
                c = rec.get("corpus")
                if c in refs and rec.get("hash"):
                    refs[c]["hash"] = rec["hash"]
    rows = [
        json.loads(line)
        for line in (out / "runs.jsonl").read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    registered = (
        prov.get("strict_i9") is True
        and prov.get("smoke") is not True
        and int(prov["rounds"]) == ROUNDS
        and str(prov["settle_s"]) == SETTLE_S
        and int(prov["prespin_ms"]) == PRESPIN_MS
        and tuple(prov["wikidata_counts"]) == WIKIDATA_COUNTS
        and tuple(prov["guard_corpora"]) == GUARD_CORPORA
        and tuple(prov["guard_counts"]) == GUARD_COUNTS
        and str(prov.get("base_features", BASE_FEATURES)) == BASE_FEATURES
        and str(prov.get("cand_features", CAND_FEATURES)) == CAND_FEATURES
    )
    summary = score(
        rows,
        refs,
        cand_exe=bins["cand"]["path"],
        rounds=int(prov["rounds"]),
        wikidata_counts=tuple(prov["wikidata_counts"]),
        guard_corpora=tuple(prov["guard_corpora"]),
        guard_counts=tuple(prov["guard_counts"]),
        distinct_binaries=bool(bins.get("distinct_binaries", False)),
        host_ok=True,
    )
    summary = _apply_registered_guard(summary, registered=registered, smoke=False)
    save(out / "summary.json", summary)
    txt = format_summary(summary)
    (out / "summary.txt").write_text(txt, encoding="utf-8")
    (out / "outcome.txt").write_text(
        f"{summary['verdict']}: {summary['reason']}\n", encoding="utf-8"
    )
    print(txt, end="")
    return summary


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_run = sub.add_parser("run", help="Execute the full-guard C6 adoption run (or --smoke)")
    p_run.add_argument("out", type=Path, help="Output directory for artifacts")
    p_run.add_argument("--smoke", action="store_true", help="Compact local VM smoke test (VOID)")
    p_run.add_argument("--allow-any-host", action="store_true", help="Allow non-i9 host (VOID)")
    p_run.add_argument("--rounds", type=int, default=None, help="Override paired rounds (VOID)")
    p_run.add_argument(
        "--settle", type=str, default=None, help="Override ab --settle seconds (VOID)"
    )
    p_run.add_argument("--prespin-ms", type=int, default=None, help="Override prespin ms (VOID)")
    p_run.add_argument(
        "--base-features", type=str, default=BASE_FEATURES, help="Base Cargo features"
    )
    p_run.add_argument(
        "--cand-features", type=str, default=CAND_FEATURES, help="Cand Cargo features"
    )
    p_run.add_argument("--base-ab", type=Path, default=None, help="Pre-built base ab binary")
    p_run.add_argument("--cand-ab", type=Path, default=None, help="Pre-built cand ab binary")
    p_run.add_argument("--windows-exe", type=Path, default=None, help="Pre-built windows binary")

    p_score = sub.add_parser("score", help="Re-score an archived run directory")
    p_score.add_argument("out", type=Path, help="Run directory containing runs.jsonl")
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    try:
        if args.cmd == "run":
            res = run_adoption(
                args.out,
                smoke=args.smoke,
                allow_any_host=args.allow_any_host,
                rounds=args.rounds,
                settle_s=args.settle,
                prespin_ms=args.prespin_ms,
                base_features=args.base_features,
                cand_features=args.cand_features,
                prebuilt_base=args.base_ab,
                prebuilt_cand=args.cand_ab,
                prebuilt_windows=args.windows_exe,
            )
            if res["verdict"] == "VOID":
                return 0 if (args.smoke and res.get("smoke_ok")) else 1
            return 0
        if args.cmd == "score":
            res = score_dir(args.out)
            return 1 if res["verdict"] == "VOID" else 0
    except InvalidRun as exc:
        print(f"VOID: {exc}", file=sys.stderr)
        if getattr(args, "out", None):
            out = Path(args.out)
            out.mkdir(parents=True, exist_ok=True)
            (out / "outcome.txt").write_text(f"VOID: {exc}\n", encoding="utf-8")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
