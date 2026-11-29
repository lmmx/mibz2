#!/usr/bin/env python3
"""Frozen C6 physical i9-10900K adoption run for `input-window-rss-trim` against its master parent.

The candidate is this checkout's HEAD (the ready tag on PR #1660): master at BASE plus the four
owned files (`src/read.rs`, `src/parallel.rs`, `src/stream.rs`, `src/trace.rs`) trimming
CHUNK/COMPACT to 512 KiB, LOOKAHEAD to 1 MiB, and adding O(1)-amortised pre-growth compaction.
The control is BASE itself. Decision rules are frozen in the registration before any i9 data.

Claim: frontier/claims/input-window-rss-trim.toml
Registration: docs/journal/2026-11-29-input-window-rss-trim/registration.md

Usage:
    python3 bench/input_window_rss_trim.py run OUT_DIR [--smoke]
    python3 bench/input_window_rss_trim.py score OUT_DIR
"""

from __future__ import annotations

import argparse
import json
import math
import os
from pathlib import Path
import re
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
    bootstrap_median_ci,
    build_arms,
    canonical_arm,
    check_baseline_env,
    check_host_i9,
    check_no_quota,
    output,
    position_stratified_ci,
    prepare_inputs,
    run_ab_group,
    save,
)
from mtf_fold import paired_ratio_ci  # noqa: E402

ROOT = BENCH_DIR.parent
REGISTRATION = ROOT / "docs/journal/2026-11-29-input-window-rss-trim/registration.md"

# The master merge base of PR #1660 (control), frozen before any data.
BASE = "8904c6a975ea277feaafdbc34109408e7a56fb41"
# Every path that can change the decoder or harness binaries; between BASE and HEAD only
# CANDIDATE_FILES may differ under them.
DECODER_PATHS = ("src", "Cargo.toml", "Cargo.lock", "build.rs", "examples", "benches")
CANDIDATE_FILES = ("src/parallel.rs", "src/read.rs", "src/stream.rs", "src/trace.rs")

# Expected constant transitions verified by check_source (BASE -> HEAD).
EXPECTED_CONSTANTS: tuple[tuple[str, str, str, str], ...] = (
    (
        "src/read.rs",
        "CHUNK",
        r"const\s+CHUNK:\s*usize\s*=\s*4\s*<<\s*20;",
        r"const\s+CHUNK:\s*usize\s*=\s*512\s*<<\s*10;",
    ),
    (
        "src/read.rs",
        "COMPACT",
        r"const\s+COMPACT:\s*usize\s*=\s*4\s*<<\s*20;",
        r"const\s+COMPACT:\s*usize\s*=\s*512\s*<<\s*10;",
    ),
    (
        "src/parallel.rs",
        "COMPACT",
        r"const\s+COMPACT:\s*usize\s*=\s*4\s*<<\s*20;",
        r"const\s+COMPACT:\s*usize\s*=\s*512\s*<<\s*10;",
    ),
    (
        "src/stream.rs",
        "LOOKAHEAD",
        r"const\s+LOOKAHEAD:\s*usize\s*=\s*2\s*<<\s*20;",
        r"const\s+LOOKAHEAD:\s*usize\s*=\s*1\s*<<\s*20;",
    ),
    (
        "src/trace.rs",
        "LOOKAHEAD",
        r"const\s+LOOKAHEAD:\s*usize\s*=\s*2\s*<<\s*20;",
        r"const\s+LOOKAHEAD:\s*usize\s*=\s*1\s*<<\s*20;",
    ),
    (
        "src/trace.rs",
        "CHUNK",
        r"const\s+CHUNK:\s*usize\s*=\s*4\s*<<\s*20;",
        r"const\s+CHUNK:\s*usize\s*=\s*512\s*<<\s*10;",
    ),
)

# Each cell is (label, corpus, threads, ab_arm).
# wikidata/1 uses mibz2-workers-lazy (1W parallel feeder + ChannelSource, matching Gate 2 & claim);
# wikidata/1-seq uses mibz2 (sequential BzReader::new + ReadSource);
# wikidata/6..12 and guard/8 use mibz2 (production parallel); guard/1 uses mibz2-workers-lazy.
WIKIDATA_PAR_COUNTS = (6, 8, 10, 12)
GUARD_COUNTS = (1, 8)
PRIMARY = ("wikidata", "text")
ROUNDS = 16
SETTLE_S = "2"
PRESPIN_MS = 100
MAX_BUSY = "1.5"

# Frozen decision constants (registration section 4).
WIKIDATA_1W_RSS_MAX = 0.550
WIKIDATA_8W_RSS_MAX = 0.750
POLICY_PRIMARY_RSS_CI_HI_MAX = 0.900
ANY_CELL_RSS_MAX = 1.050
# Clause 4a (C6 review amendment, before data): PERFORMANCE-POLICY.md section 2 memory-gain rule 2,
# no primary corpus slower beyond noise. Clause 4b keeps the claim's 1.020 on secondary cells.
PRIMARY_WALL_CI_LO_MAX = 1.000
SECONDARY_WALL_CI_LO_MAX = 1.020
SECONDARY_WALL_POINT_MAX = 1.050

CELLS: tuple[tuple[str, str, int, str], ...] = (
    ("wikidata/1", "wikidata", 1, "mibz2-workers-lazy"),
    ("wikidata/1-seq", "wikidata", 1, "mibz2"),
    *(("wikidata/" + str(k), "wikidata", k, "mibz2") for k in WIKIDATA_PAR_COUNTS),
    *(
        (f"{name}/{k}", name, k, "mibz2-workers-lazy" if k == 1 else "mibz2")
        for name in GUARD_CORPORA
        for k in GUARD_COUNTS
    ),
)


def _base_arm_name(label: str) -> str:
    """Extract the `ab` arm name before any `@<path>` suffix."""
    return label.split("@", 1)[0]


def check_source(root: Path = ROOT, base: str = BASE) -> dict[str, Any]:
    """VOID unless HEAD is BASE plus exactly CANDIDATE_FILES with the registered constant trims.

    Works on a shallow (`--depth 1`) checkout too: BASE is fetched alone at depth 1, and the
    ancestry check, which a shallow history cannot answer, is skipped and recorded. The tree diff
    alone fixes what is built in each arm.
    """
    if output("git", "status", "--porcelain", "--untracked-files=no", cwd=root):
        raise InvalidRun("recipe checkout has tracked changes")
    head = output("git", "rev-parse", "HEAD", cwd=root)
    shallow = output("git", "rev-parse", "--is-shallow-repository", cwd=root) == "true"
    if subprocess.run(
        ["git", "cat-file", "-e", f"{base}^{{commit}}"], cwd=root, capture_output=True
    ).returncode:
        fetch = [
            "git",
            "fetch",
            "-q",
            "--no-tags",
            *(["--depth=1"] if shallow else []),
            "origin",
            base,
        ]
        if subprocess.run(fetch, cwd=root).returncode:
            raise InvalidRun(f"cannot fetch BASE {base} from origin")
    ancestry: bool | None = None
    if not shallow:
        ancestry = not subprocess.run(
            ["git", "merge-base", "--is-ancestor", base, head], cwd=root
        ).returncode
        if not ancestry:
            raise InvalidRun(f"BASE {base} is not an ancestor of HEAD {head}")
    changed = output("git", "diff", "--name-only", base, head, "--", *DECODER_PATHS, cwd=root)
    changed_set = tuple(sorted(filter(None, changed.splitlines())))
    if changed_set != tuple(sorted(CANDIDATE_FILES)):
        raise InvalidRun(f"decoder paths changed between BASE and HEAD: {changed_set}")

    constants_checked: list[str] = []
    for path, name, base_pat, cand_pat in EXPECTED_CONSTANTS:
        base_src = output("git", "show", f"{base}:{path}", cwd=root)
        cand_src = output("git", "show", f"{head}:{path}", cwd=root)
        if not re.search(base_pat, base_src):
            raise InvalidRun(f"BASE {base} missing expected {name} in {path}")
        if not re.search(cand_pat, cand_src):
            raise InvalidRun(f"HEAD {head} missing expected trimmed {name} in {path}")
        constants_checked.append(f"{path}:{name}")

    return {
        "head": head,
        "base": base,
        "decoder_diff": list(changed_set),
        "constants_checked": constants_checked,
        "shallow": shallow,
        "ancestry_checked": ancestry,
    }


def verify_parity(
    out: Path,
    bins: dict[str, Path],
    files: dict[str, Path],
    refs: dict[str, dict[str, Any]],
    cells: tuple[tuple[str, str, int, str], ...] = CELLS,
) -> None:
    """Untimed AB_SHA256=1 `ab child <arm>` on every cell, both arms, against C libbzip2."""
    env = {**os.environ, "AB_SHA256": "1"}
    with (out / "parity.jsonl").open("w", encoding="utf-8", buffering=1) as log:
        for label, corpus, k, ab_arm in cells:
            ref = refs[corpus]
            for arm, key in (("base", "base_ab"), ("cand", "cand_ab")):
                done = subprocess.run(
                    [str(bins[key]), "child", ab_arm, str(k), str(files[corpus])],
                    capture_output=True,
                    text=True,
                    timeout=300,
                    env=env,
                )
                if done.returncode != 0:
                    raise InvalidRun(
                        f"parity child failed on {arm}/{label} ({ab_arm}): {done.stderr.strip()}"
                    )
                row = json.loads(done.stdout.strip())
                if row.get("err") not in (None, ""):
                    raise InvalidRun(f"parity decoder error on {arm}/{label}: {row.get('err')}")
                if row.get("out") != ref["out"] or row.get("sha256") != ref["sha256"]:
                    raise InvalidRun(f"parity mismatch against libbzip2 on {arm}/{label}")
                if not row.get("hash") or ref.setdefault("hash", row["hash"]) != row["hash"]:
                    raise InvalidRun(f"64-bit hash missing or differing on {label}")
                log.write(
                    json.dumps(
                        {
                            "cell": label,
                            "arm": arm,
                            "ab_arm": ab_arm,
                            "corpus": corpus,
                            "k": k,
                            **row,
                        }
                    )
                    + "\n"
                )


def collect(
    rows: list[dict[str, Any]],
    refs: dict[str, dict[str, Any]],
    rounds: int,
    cells: tuple[tuple[str, str, int, str], ...],
    cand_exe: Path | str | None = None,
) -> tuple[dict[tuple[str, int, str], dict[str, Any]], dict[tuple[str, int], list[str]]]:
    """Validate every timed row; return {(cell_label, round, arm): row} and arm order per pair."""
    lookup = {(corpus, k, ab_arm): label for label, corpus, k, ab_arm in cells}
    by_key: dict[tuple[str, int, str], dict[str, Any]] = {}
    order: dict[tuple[str, int], list[str]] = {}
    for row in rows:
        corpus = str(row.get("corpus") or Path(str(row.get("file", ""))).stem)
        if corpus == "wikidata-single":
            corpus = "wikidata"
        k, r = int(row["threads"]), int(row["round"])
        raw_arm = str(row["arm"])
        ab_arm = _base_arm_name(raw_arm)
        arm = canonical_arm(raw_arm, cand_exe=cand_exe)
        label = lookup.get((corpus, k, ab_arm))
        if label is None or not 0 <= r < rounds:
            raise InvalidRun(f"unexpected sample {(corpus, k, ab_arm, r)}")
        key = (label, r, arm)
        if key in by_key:
            raise InvalidRun(f"duplicate sample {key}")
        ref = refs.get(corpus)
        if ref is None or row.get("err") not in (None, ""):
            raise InvalidRun(f"decoder error or missing reference on {key}")
        if row.get("out") != ref["out"] or ("hash" in ref and row.get("hash") != ref["hash"]):
            raise InvalidRun(f"output mismatch on {key}")
        for field in ("wall", "rss_kb"):
            v = row.get(field)
            if not (isinstance(v, (int, float)) and math.isfinite(v) and v > 0):
                raise InvalidRun(f"invalid {field} on {key}")
        by_key[key] = row
        order.setdefault((label, r), []).append(arm)
    if len(by_key) != len(cells) * rounds * 2:
        raise InvalidRun(f"incomplete grid: {len(by_key)} of {len(cells) * rounds * 2} samples")
    return by_key, order


def _extract_cpr(row: dict[str, Any]) -> float | None:
    ms = row.get("machine_state")
    if not isinstance(ms, dict):
        return None
    val = ms.get("cycles_per_ref")
    if isinstance(val, (int, float)) and math.isfinite(val) and val > 0:
        return float(val)
    return None


def cell_stats(
    by_key: dict[tuple[str, int, str], dict[str, Any]],
    order: dict[tuple[str, int], list[str]],
    label: str,
    corpus: str,
    k: int,
    ab_arm: str,
    rounds: int,
) -> dict[str, Any]:
    pairs = [(by_key[label, r, "base"], by_key[label, r, "cand"]) for r in range(rounds)]
    bw = [float(b["wall"]) for b, _ in pairs]
    cw = [float(c["wall"]) for _, c in pairs]
    br = [float(b["rss_kb"]) for b, _ in pairs]
    cr = [float(c["rss_kb"]) for _, c in pairs]
    w_ratio, w_lo, w_hi = paired_ratio_ci(cw, bw)
    r_gm, r_lo, r_hi = paired_ratio_ci(cr, br)
    if not all(math.isfinite(x) and x > 0 for x in (w_ratio, w_lo, w_hi, r_gm, r_lo, r_hi)):
        raise InvalidRun(f"undefined confidence interval at {label}")
    by_pos: dict[int, list[tuple[float, float]]] = {0: [], 1: []}
    base_cprs: list[float] = []
    cand_cprs: list[float] = []
    for r, (b_row, c_row) in enumerate(pairs):
        seq = order.get((label, r), [])
        by_pos[1 if len(seq) == 2 and seq[1] == "cand" else 0].append(
            (float(b_row["wall"]), float(c_row["wall"]))
        )
        if (bc := _extract_cpr(b_row)) is not None:
            base_cprs.append(bc)
        if (cc := _extract_cpr(c_row)) is not None:
            cand_cprs.append(cc)
    w_med, w_blo, w_bhi = bootstrap_median_ci([c / b for b, c in zip(bw, cw, strict=True)])
    rss_ratios = [c / b for b, c in zip(br, cr, strict=True)]
    r_med, r_blo, r_bhi = bootstrap_median_ci(rss_ratios)
    cpr = (
        {
            "base_median": statistics.median(base_cprs),
            "cand_median": statistics.median(cand_cprs),
            "ratio": statistics.median(cand_cprs) / statistics.median(base_cprs),
        }
        if base_cprs and cand_cprs
        else None
    )
    return {
        "cell": label,
        "corpus": corpus,
        "threads": k,
        "arm_name": ab_arm,
        "class": "primary" if corpus in PRIMARY else "secondary",
        "wall_ratio": w_ratio,
        "wall_ci95": [w_lo, w_hi],
        "wall_base_median": statistics.median(bw),
        "wall_cand_median": statistics.median(cw),
        "wall_paired_median": w_med,
        "wall_boot_ci95": [w_blo, w_bhi],
        "position_stratified": position_stratified_ci(by_pos),
        "rss_ratio": statistics.median(rss_ratios),
        "rss_gm_ratio": r_gm,
        "rss_ci95": [r_lo, r_hi],
        "rss_boot_ci95": [r_blo, r_bhi],
        "rss_base_median_kib": statistics.median(br),
        "rss_cand_median_kib": statistics.median(cr),
        "cycles_per_ref": cpr,
    }


def decide(cells: dict[str, dict[str, Any]]) -> dict[str, Any]:
    """The frozen C6 rule (registration section 4): PASS iff clauses 1-5 hold; RERUN if only 4a fails."""
    findings: list[str] = []

    c1w = cells.get("wikidata/1")
    if c1w is None:
        findings.append("clause 1: missing wikidata/1 cell")
    else:
        if c1w["rss_ratio"] > WIKIDATA_1W_RSS_MAX:
            findings.append(
                f"clause 1: wikidata/1 median RSS ratio {c1w['rss_ratio']:.4f} > {WIKIDATA_1W_RSS_MAX:.3f}"
            )
        if c1w["rss_ci95"][1] >= POLICY_PRIMARY_RSS_CI_HI_MAX:
            findings.append(
                f"clause 1: wikidata/1 RSS 95% CI upper {c1w['rss_ci95'][1]:.4f} >= {POLICY_PRIMARY_RSS_CI_HI_MAX:.3f}"
            )

    c8w = cells.get("wikidata/8")
    if c8w is None:
        findings.append("clause 2: missing wikidata/8 cell")
    else:
        if c8w["rss_ratio"] > WIKIDATA_8W_RSS_MAX:
            findings.append(
                f"clause 2: wikidata/8 median RSS ratio {c8w['rss_ratio']:.4f} > {WIKIDATA_8W_RSS_MAX:.3f}"
            )
        if c8w["rss_ci95"][1] >= POLICY_PRIMARY_RSS_CI_HI_MAX:
            findings.append(
                f"clause 2: wikidata/8 RSS 95% CI upper {c8w['rss_ci95'][1]:.4f} >= {POLICY_PRIMARY_RSS_CI_HI_MAX:.3f}"
            )

    for name, c in cells.items():
        if c["rss_ratio"] > ANY_CELL_RSS_MAX:
            findings.append(
                f"clause 3: {name} median RSS ratio {c['rss_ratio']:.4f} > {ANY_CELL_RSS_MAX:.3f}"
            )

    primary_flags: list[str] = []
    for name, c in cells.items():
        if c["class"] == "primary":
            if c["wall_ci95"][0] > PRIMARY_WALL_CI_LO_MAX:
                primary_flags.append(
                    f"clause 4a: {name} primary wall 95% CI lower {c['wall_ci95'][0]:.4f}"
                    f" > {PRIMARY_WALL_CI_LO_MAX:.3f}"
                )
        elif c["wall_ci95"][0] > SECONDARY_WALL_CI_LO_MAX:
            findings.append(
                f"clause 4b: {name} wall 95% CI lower {c['wall_ci95'][0]:.4f}"
                f" > {SECONDARY_WALL_CI_LO_MAX:.3f}"
            )

    secondary_slower_points: list[str] = []
    for name, c in cells.items():
        if c["class"] != "secondary":
            continue
        if c["wall_ratio"] > SECONDARY_WALL_POINT_MAX:
            findings.append(
                f"clause 5: {name} secondary wall ratio {c['wall_ratio']:.4f} > {SECONDARY_WALL_POINT_MAX:.3f}"
            )
        elif c["wall_ratio"] > 1.0:
            secondary_slower_points.append(f"{name} {c['wall_ratio']:.4f}")

    primary_slower_beyond_noise = sorted(
        f"{name} [{c['wall_ci95'][0]:.4f}, {c['wall_ci95'][1]:.4f}]"
        for name, c in cells.items()
        if c["class"] == "primary" and c["wall_ci95"][0] > 1.0
    )

    # PERFORMANCE-POLICY.md section 2: "Only a flagged primary regression gets one re-run; if it
    # shows again, it stands." A run failing only clause 4a is RERUN; the recipe is run once more
    # unchanged and that bundle decides, a RERUN there reading as STOP (registration section 4).
    if findings:
        verdict = "STOP"
    elif primary_flags:
        verdict = "RERUN"
    else:
        verdict = "PASS"
    return {
        "verdict": verdict,
        "findings": findings + primary_flags,
        "secondary_slower_points": sorted(secondary_slower_points),
        "primary_slower_beyond_noise": primary_slower_beyond_noise,
    }


def score(
    rows: list[dict[str, Any]],
    refs: dict[str, dict[str, Any]],
    rounds: int = ROUNDS,
    cells: tuple[tuple[str, str, int, str], ...] = CELLS,
    cand_exe: Path | str | None = None,
) -> dict[str, Any]:
    by_key, order = collect(rows, refs, rounds, cells, cand_exe)
    stats = {
        label: cell_stats(by_key, order, label, corpus, k, ab_arm, rounds)
        for label, corpus, k, ab_arm in cells
    }
    return {**decide(stats), "cells": stats}


def format_summary(summary: dict[str, Any]) -> str:
    lines = [f"{summary['verdict']}: {'; '.join(summary.get('findings') or ['clauses 1-5 hold'])}"]
    if summary.get("primary_slower_beyond_noise"):
        lines.append(
            "primary_slower_beyond_noise (diagnostic): "
            + ", ".join(summary["primary_slower_beyond_noise"])
        )
    for name, c in summary.get("cells", {}).items():
        wlo, whi = c["wall_ci95"]
        rlo, rhi = c["rss_ci95"]
        lines.append(
            f"{name:<15s} {c['arm_name']:<18s} {c['class']:<9s} "
            f"wall {c['wall_ratio']:.4f} [{wlo:.4f}, {whi:.4f}] "
            f"rss {c['rss_ratio']:.4f} [{rlo:.4f}, {rhi:.4f}] "
            f"({c['rss_base_median_kib'] / 1024:.1f}->{c['rss_cand_median_kib'] / 1024:.1f} MiB)"
        )
    return "\n".join(lines) + "\n"


def run(out: Path, smoke: bool = False) -> dict[str, Any]:
    out.mkdir(parents=True, exist_ok=True)
    check_baseline_env()
    toolchain = output("rustc", "-Vv")
    if not smoke and not toolchain.startswith("rustc 1.99.1 "):
        raise InvalidRun("registered toolchain requires Rust 1.99.1")
    (out / "toolchain.txt").write_text(toolchain + "\n", encoding="utf-8")
    shutil.copyfile(REGISTRATION, out / "registration.md")
    source = check_source()
    host = check_host_i9(out, require_i9=not smoke)
    rounds = 2 if smoke else ROUNDS
    w_par = (2,) if smoke else WIKIDATA_PAR_COUNTS
    g_counts = (1, 2) if smoke else GUARD_COUNTS
    guards = ("text", "runs") if smoke else GUARD_CORPORA
    cells: tuple[tuple[str, str, int, str], ...] = (
        ("wikidata/1", "wikidata", 1, "mibz2-workers-lazy"),
        ("wikidata/1-seq", "wikidata", 1, "mibz2"),
        *(("wikidata/" + str(k), "wikidata", k, "mibz2") for k in w_par),
        *(
            (f"{name}/{k}", name, k, "mibz2-workers-lazy" if k == 1 else "mibz2")
            for name in guards
            for k in g_counts
        ),
    )
    settle, prespin = ("0", 0) if smoke else (SETTLE_S, PRESPIN_MS)
    save(
        out / "provenance.json",
        {**source, "smoke": smoke, "rounds": rounds, "settle_s": settle, "prespin_ms": prespin},
    )
    with tempfile.TemporaryDirectory(prefix="input-window-rss-trim-", dir=out.parent) as td:
        tmp = Path(td)
        base_root = tmp / "base"
        subprocess.run(
            ["git", "worktree", "add", "-q", "--detach", str(base_root), BASE], cwd=ROOT, check=True
        )
        try:
            clean = {k: v for k, v in os.environ.items() if not k.endswith("RUSTFLAGS")}
            cand_target = tmp / "target-cand"
            subprocess.run(
                ["cargo", "build", "--release", "--locked", "--example", "ab"],
                cwd=ROOT,
                check=True,
                env={**clean, "CARGO_TARGET_DIR": str(cand_target)},
            )
            cand_ab = tmp / "cand-ab"
            shutil.copy2(cand_target / "release/examples/ab", cand_ab)
            bins, bin_meta = build_arms(
                out, tmp, root=base_root, base_features="", cand_features="", prebuilt_cand=cand_ab
            )
            save(
                out / "identity.json",
                {
                    "constants_checked": source["constants_checked"],
                    "decoder_diff": source["decoder_diff"],
                    "base_ab_sha256": bin_meta["base"]["sha256"],
                    "cand_ab_sha256": bin_meta["cand"]["sha256"],
                    "distinct_binaries": bin_meta["distinct_binaries"],
                },
            )
            files, refs = prepare_inputs(
                out, tmp, bins, root=ROOT, smoke=smoke, guard_corpora=guards
            )
            verify_parity(out, bins, files, refs, cells=cells)
            facts = output(str(bins["base_ab"]), "env", "--facts")
            (out / "env-facts.json").write_text(facts + "\n", encoding="utf-8")
            check_no_quota(json.loads(facts))
            common = dict(
                rounds=rounds,
                pin_cpu=int(host["pin_cpu"]),
                prespin_ms=prespin,
                settle_s=settle,
                max_busy=MAX_BUSY,
                machine_state=not smoke,
            )
            rows: list[dict[str, Any]] = []
            # Group 1: wikidata 1W (mibz2-workers-lazy)
            rows += run_ab_group(
                bins["base_ab"],
                bins["cand_ab"],
                out / "wikidata-1w.jsonl",
                arm_name="mibz2-workers-lazy",
                counts=(1,),
                corpus_paths=[files["wikidata"]],
                **common,
            )
            # Group 2: wikidata 1T-seq + parallel 6/8/10/12W (mibz2)
            rows += run_ab_group(
                bins["base_ab"],
                bins["cand_ab"],
                out / "wikidata-mibz2.jsonl",
                arm_name="mibz2",
                counts=(1, *w_par),
                corpus_paths=[files["wikidata"]],
                **common,
            )
            # Group 3: 6 guard corpora at 1W (mibz2-workers-lazy)
            rows += run_ab_group(
                bins["base_ab"],
                bins["cand_ab"],
                out / "guards-1w.jsonl",
                arm_name="mibz2-workers-lazy",
                counts=(g_counts[0],),
                corpus_paths=[files[n] for n in guards],
                **common,
            )
            # Group 4: 6 guard corpora at 8W (mibz2)
            rows += run_ab_group(
                bins["base_ab"],
                bins["cand_ab"],
                out / "guards-8w.jsonl",
                arm_name="mibz2",
                counts=(g_counts[1],),
                corpus_paths=[files[n] for n in guards],
                **common,
            )
            with (out / "runs.jsonl").open("x", encoding="utf-8") as fh:
                for row in rows:
                    fh.write(json.dumps(row, allow_nan=False) + "\n")
            save(out / "refs.json", refs)
            summary = score(rows, refs, rounds=rounds, cells=cells, cand_exe=bins["cand_ab"])
        finally:
            subprocess.run(["git", "worktree", "remove", "--force", str(base_root)], cwd=ROOT)
    if smoke:
        summary["verdict"] = f"SMOKE ({summary['verdict']}; not the registered run)"
    save(out / "summary.json", summary)
    text = format_summary(summary)
    (out / "summary.txt").write_text(text, encoding="utf-8")
    (out / "outcome.txt").write_text(text.splitlines()[0] + "\n", encoding="utf-8")
    print(text, end="")
    return summary


def score_dir(out: Path) -> dict[str, Any]:
    prov = json.loads((out / "provenance.json").read_text(encoding="utf-8"))
    refs = json.loads((out / "refs.json").read_text(encoding="utf-8"))
    rows = [json.loads(x) for x in (out / "runs.jsonl").read_text().splitlines() if x.strip()]
    if prov.get("smoke") or int(prov["rounds"]) != ROUNDS or prov.get("base") != BASE:
        return {"verdict": "VOID", "findings": ["not the registered run"]}
    return score(rows, refs)


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    p_run = sub.add_parser("run")
    p_run.add_argument("out", type=Path)
    p_run.add_argument("--smoke", action="store_true", help="any host, 2 rounds; decides nothing")
    p_score = sub.add_parser("score")
    p_score.add_argument("out", type=Path)
    args = p.parse_args(argv)
    out = args.out.resolve()
    if args.cmd == "score":
        print(format_summary(score_dir(out)), end="")
        return 0
    try:
        run(out, smoke=args.smoke)
    except InvalidRun as err:
        out.mkdir(parents=True, exist_ok=True)
        (out / "outcome.txt").write_text(f"VOID: {err}\n", encoding="utf-8")
        print(f"VOID: {err}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
