#!/usr/bin/env python3
"""Frozen C6 physical i9-10900K adoption run for default OpenCells A5 + A6a redesign.

Compares HEAD (`BASE` plus `src/open.rs`, `src/open/checks.rs`, `src/open/outq.rs`, and
`src/runs.rs` — guarded `1008/1024` `OutQ16`, packed `Slot8` + `OutQMeta` with lazy `thin[a]`,
and 256-record batch-hoisted injective `process_chunk_slot8` with outlined `#[cold] take_thick`)
against `BASE` itself under `#![forbid(unsafe_code)]` in `src/open.rs` and `src/open/outq.rs`.

Claim: frontier/claims/default-a5a6a-fast-build.toml
Registration: docs/journal/2026-11-28-default-a5a6a-fast/registration.md

Usage:
    python3 bench/default_a5a6a_i9.py run OUT_DIR [--smoke]
    python3 bench/default_a5a6a_i9.py score OUT_DIR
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
    arm_for_threads,
    bootstrap_median_ci,
    build_arms,
    canonical_arm,
    check_host_i9,
    output,
    position_stratified_ci,
    prepare_inputs,
    run_ab_group,
)
from mtf_fold import paired_ratio_ci  # noqa: E402

ROOT = BENCH_DIR.parent
REGISTRATION = ROOT / "docs/journal/2026-11-28-default-a5a6a-fast/registration.md"

# Master control commit frozen before any workstation data.
BASE = "a5b51da269c11b028a614dfd3faa82c3feb92b47"
DECODER_PATHS = ("src", "Cargo.toml", "Cargo.lock", "build.rs", "examples", "benches")
CANDIDATE_FILES = (
    "src/open.rs",
    "src/open/checks.rs",
    "src/open/outq.rs",
    "src/runs.rs",
)

WIKIDATA_COUNTS = (1, 6, 8, 10)
GUARD_COUNTS = (1, 8)
PRIMARY = ("wikidata", "text")
ROUNDS = 16
SETTLE_S = "2"
PRESPIN_MS = 100
MAX_BUSY = "1.5"

CELLS = tuple(("wikidata", k) for k in WIKIDATA_COUNTS) + tuple(
    (name, k) for name in GUARD_CORPORA for k in GUARD_COUNTS
)

# Frozen decision thresholds (registration §4 + rss-bound-calibration.md §5).
WIKIDATA_1W_HI_MAX = 0.960  # >= 4.0% single-worker OpenCells cut (claim stop_test)
WIKIDATA_8W_HI_MAX = 1.000  # strict < 1.000 on shipped 8W default (PERFORMANCE-POLICY §2 rule 1)
GUARD_CI_LO_MAX = 1.020  # zero guard regression (claim stop_test)
SECONDARY_FREE = 1.050  # <= 5% point slower: accepted and listed
SECONDARY_TRADE = 1.100  # 5-10% point slower: requires >= 2x primary gain at same k
RSS_1W_GM_MAX = 1.005  # calibrated zero-heap k=1 paired GM band (rss-bound-calibration §5)
RSS_1W_DELTA_KIB_MAX = 256.0  # or <= +0.25 MiB median delta at k=1
RSS_MT_PRIMARY_GM_MAX = 1.030  # calibrated zero-heap k>=4 wikidata/text paired GM band
RSS_MT_SECONDARY_GM_MAX = 1.050  # calibrated zero-heap k>=4 high-variance guards paired GM band
RSS_HARD_MAX = 1.100  # PERFORMANCE-POLICY §2 rule 4 ceiling

RUSTFLAGS_ENV_VARS = ("RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")

# Demangled symbol matchers for objdump -dC / nm -C hygiene verification.
PROCESS_CHUNK_RE = re.compile(
    r"mibz2::open::process_chunk_slot8(?:::)?<true,\s*true>(?:::h[0-9a-f]+)?$"
)
TAKE_THICK_RE = re.compile(r"mibz2::open::take_thick(?:(?:::)?<[^>]+>)?(?:::h[0-9a-f]+)?$")
PUSH_SLOW_RE = re.compile(
    r"<?mibz2::open::outq::OutQMeta<1008,\s*1024>>?::push_slow(?:::h[0-9a-f]+)?$"
)
YMM_RE = re.compile(r"%ymm\d+|ymm\d+", re.IGNORECASE)


def _sanitize_json(obj: Any) -> Any:
    """Recursively replace any non-finite float with None before strict allow_nan=False JSON."""
    if isinstance(obj, float):
        return obj if math.isfinite(obj) else None
    if isinstance(obj, dict):
        return {str(k): _sanitize_json(v) for k, v in obj.items()}
    if isinstance(obj, (list, tuple)):
        return [_sanitize_json(v) for v in obj]
    return obj


def save(path: Path, obj: Any) -> None:
    clean = _sanitize_json(obj)
    path.write_text(json.dumps(clean, indent=2, allow_nan=False) + "\n", encoding="utf-8")


def check_baseline_env(env: dict[str, str] | None = None) -> None:
    """Enforce default baseline x86-64 codegen with no RUSTFLAGS or CARGO_PROFILE_RELEASE_*."""
    cur = os.environ if env is None else env
    for key, val in sorted(cur.items()):
        if not val.strip():
            continue
        if key in RUSTFLAGS_ENV_VARS or key.startswith("CARGO_PROFILE_RELEASE_"):
            raise InvalidRun(
                f"non-empty {key}={val!r}; registered adoption run requires baseline codegen"
            )


def clean_build_env(env: dict[str, str] | None = None) -> dict[str, str]:
    """Return an environment stripped of RUSTFLAGS and CARGO_PROFILE_RELEASE_* overrides."""
    cur = os.environ if env is None else env
    return {
        k: v
        for k, v in cur.items()
        if k not in RUSTFLAGS_ENV_VARS and not k.startswith("CARGO_PROFILE_RELEASE_")
    }


def check_no_quota(facts: dict[str, Any]) -> None:
    """Fail closed under a CPU quota; supports both scalar and dict `ab env --facts/1` shapes."""
    if not isinstance(facts, dict) or "cpu_quota" not in facts:
        raise InvalidRun("registered run requires cpu_quota in env-facts.json")
    quota = facts["cpu_quota"]
    if quota is None:
        return
    if isinstance(quota, dict) and quota.get("state") == "unlimited" and quota.get("cpus") is None:
        return
    raise InvalidRun(f"registered run requires no CPU quota; cgroup quota is {quota!r}")


def check_source(root: Path = ROOT, base: str = BASE) -> dict[str, Any]:
    """VOID unless HEAD is BASE plus exactly CANDIDATE_FILES under every decoder path.

    Shallow-safe: on a `--depth 1` checkout, BASE is fetched alone at depth 1 and ancestry is
    recorded as `None`; the tree diff fixes what each arm builds.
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
    return {
        "head": head,
        "base": base,
        "decoder_diff": list(changed_set),
        "shallow": shallow,
        "ancestry_checked": ancestry,
    }


def _find_symbols(exe: Path) -> list[tuple[str, str]]:
    """Return `(mangled, demangled)` pairs from `nm -p` and `nm -p -C`."""
    raw = output("nm", "-p", "--defined-only", str(exe)).splitlines()
    dem = output("nm", "-p", "-C", "--defined-only", str(exe)).splitlines()
    pairs: list[tuple[str, str]] = []
    for r_line, d_line in zip(raw, dem, strict=False):
        r_parts = r_line.split(None, 2)
        d_parts = d_line.split(None, 2)
        if len(r_parts) == 3 and len(d_parts) == 3 and r_parts[:2] == d_parts[:2]:
            pairs.append((r_parts[2], d_parts[2]))
    return pairs


def _parse_disassembly(asm: str) -> dict[str, int]:
    insn_lines = [line for line in asm.splitlines() if re.match(r"^\s+[0-9a-f]+:\s+\S+", line)]
    mnems = [line.split(":", 1)[1].strip().split()[0] for line in insn_lines]
    ymm_count = sum(1 for line in insn_lines if YMM_RE.search(line))
    return {
        "instructions": len(mnems),
        "vzeroupper": mnems.count("vzeroupper"),
        "ymm": ymm_count,
    }


def _disassemble_stats(
    exe: Path, mangled: str, demangled: str | None = None
) -> tuple[str, dict[str, int]]:
    # GNU objdump -dC matches --disassemble= against the demangled name; fall back to -d + mangled
    # if a different binutils version matches the raw symbol instead.
    if demangled is not None:
        asm = output("objdump", "-dC", "--no-show-raw-insn", f"--disassemble={demangled}", str(exe))
        stats = _parse_disassembly(asm)
        if stats["instructions"] > 0:
            return asm, stats
    asm = output("objdump", "-d", "--no-show-raw-insn", f"--disassemble={mangled}", str(exe))
    return asm, _parse_disassembly(asm)


def check_identity(out: Path, bins: dict[str, Path]) -> dict[str, Any]:
    """Verify Slot8/OutQMeta symbols & 0 vzeroupper / 0 ymm hygiene in cand, absent in base."""
    base_syms = _find_symbols(bins["base_ab"])
    cand_syms = _find_symbols(bins["cand_ab"])

    base_slot8 = [d for _, d in base_syms if "process_chunk_slot8" in d]
    if base_slot8:
        raise InvalidRun(f"base binary unexpectedly contains process_chunk_slot8: {base_slot8}")

    targets = (
        ("process_chunk_slot8", PROCESS_CHUNK_RE),
        ("take_thick", TAKE_THICK_RE),
        ("push_slow", PUSH_SLOW_RE),
    )
    cand_info: dict[str, Any] = {}
    for label, pattern in targets:
        matches = [(m, d) for m, d in cand_syms if pattern.search(d)]
        if not matches:
            raise InvalidRun(f"candidate binary missing required symbol {label}")
        mangled, demangled = matches[0]
        asm, stats = _disassemble_stats(bins["cand_ab"], mangled, demangled)
        (out / f"cand-{label}.asm").write_text(asm + "\n", encoding="utf-8")
        cand_info[label] = {"symbol": demangled, **stats}
        if stats["instructions"] == 0:
            raise InvalidRun(f"disassembly returned 0 instructions for {label} ({demangled})")
        if stats["vzeroupper"] != 0 or stats["ymm"] != 0:
            raise InvalidRun(
                f"disassembly hygiene failed for {label}: "
                f"vzeroupper={stats['vzeroupper']}, ymm={stats['ymm']}"
            )

    info = {
        "base_has_slot8": False,
        "hygiene_ok": True,
        "cand": cand_info,
    }
    save(out / "identity.json", info)
    return info


def verify_parity(
    out: Path,
    bins: dict[str, Path],
    files: dict[str, Path],
    refs: dict[str, dict[str, Any]],
    cells: tuple[tuple[str, int], ...] = CELLS,
) -> None:
    """Untimed AB_SHA256=1 `ab child` on every cell, both arms, against C libbzip2."""
    env = {**os.environ, "AB_SHA256": "1"}
    with (out / "parity.jsonl").open("w", encoding="utf-8", buffering=1) as log:
        for corpus, k in cells:
            ref = refs[corpus]
            arm_name = arm_for_threads(k)
            for arm, key in (("base", "base_ab"), ("cand", "cand_ab")):
                done = subprocess.run(
                    [str(bins[key]), "child", arm_name, str(k), str(files[corpus])],
                    capture_output=True,
                    text=True,
                    timeout=300,
                    env=env,
                )
                if done.returncode != 0:
                    raise InvalidRun(f"parity child failed on {arm}/{arm_name}/{corpus}/{k}")
                row = json.loads(done.stdout.strip())
                if row.get("err") not in (None, ""):
                    raise InvalidRun(f"parity decoder error on {arm}/{corpus}/{k}: {row['err']}")
                if row.get("out") != ref["out"] or row.get("sha256") != ref["sha256"]:
                    raise InvalidRun(f"parity mismatch against libbzip2 on {arm}/{corpus}/{k}")
                if not row.get("hash") or ref.setdefault("hash", row["hash"]) != row["hash"]:
                    raise InvalidRun(f"64-bit hash missing or differing on {corpus}/{k}")
                log.write(
                    json.dumps(
                        _sanitize_json(
                            {"arm": arm, "arm_name": arm_name, "corpus": corpus, "k": k, **row}
                        ),
                        allow_nan=False,
                    )
                    + "\n"
                )


def collect(
    rows: list[dict[str, Any]],
    refs: dict[str, dict[str, Any]],
    rounds: int,
    cells: tuple[tuple[str, int], ...],
    cand_exe: Path | str | None = None,
) -> tuple[dict[tuple[str, int, int, str], dict[str, Any]], dict[tuple[str, int, int], list[str]]]:
    """Validate every timed row; return `{(corpus, k, round, arm): row}` and round arm order."""
    expected = set(cells)
    by_key: dict[tuple[str, int, int, str], dict[str, Any]] = {}
    order: dict[tuple[str, int, int], list[str]] = {}
    for row in rows:
        corpus = str(row.get("corpus") or Path(str(row.get("file", ""))).stem)
        k, r = int(row["threads"]), int(row["round"])
        arm = canonical_arm(str(row["arm"]), cand_exe=cand_exe)
        key = (corpus, k, r, arm)
        if (corpus, k) not in expected or not 0 <= r < rounds or key in by_key:
            raise InvalidRun(f"unexpected or duplicate sample {key}")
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
        order.setdefault((corpus, k, r), []).append(arm)
    if len(by_key) != len(cells) * rounds * 2:
        raise InvalidRun(f"incomplete grid: {len(by_key)} of {len(cells) * rounds * 2} samples")
    return by_key, order


def _extract_cpr(row: dict[str, Any]) -> float | None:
    ms = row.get("machine_state")
    if isinstance(ms, dict):
        v = ms.get("cycles_per_ref")
        if isinstance(v, (int, float)) and math.isfinite(v) and v > 0:
            return float(v)
    return None


def cell_stats(
    by_key: dict[tuple[str, int, int, str], dict[str, Any]],
    order: dict[tuple[str, int, int], list[str]],
    corpus: str,
    k: int,
    rounds: int,
) -> dict[str, Any]:
    pairs = [(by_key[corpus, k, r, "base"], by_key[corpus, k, r, "cand"]) for r in range(rounds)]
    bw = [float(b["wall"]) for b, _ in pairs]
    cw = [float(c["wall"]) for _, c in pairs]
    br = [float(b["rss_kb"]) for b, _ in pairs]
    cr = [float(c["rss_kb"]) for _, c in pairs]

    w_gm, w_lo, w_hi = paired_ratio_ci(cw, bw)
    r_gm, r_lo, r_hi = paired_ratio_ci(cr, br)
    if not all(math.isfinite(x) and x > 0 for x in (w_gm, w_lo, w_hi, r_gm, r_lo, r_hi)):
        raise InvalidRun(f"undefined confidence interval at {corpus}/{k}")

    by_pos: dict[int, list[tuple[float, float]]] = {0: [], 1: []}
    for r, (b, c) in enumerate(zip(bw, cw, strict=True)):
        seq = order.get((corpus, k, r), [])
        by_pos[1 if len(seq) == 2 and seq[1] == "cand" else 0].append((b, c))
    w_med, w_blo, w_bhi = bootstrap_median_ci([c / b for b, c in zip(bw, cw, strict=True)])

    base_cprs = [v for b, _ in pairs if (v := _extract_cpr(b)) is not None]
    cand_cprs = [v for _, c in pairs if (v := _extract_cpr(c)) is not None]
    cpr_info: dict[str, Any] | None = None
    if base_cprs and cand_cprs:
        bm, cm = statistics.median(base_cprs), statistics.median(cand_cprs)
        cpr_info = {"base_median": bm, "cand_median": cm, "ratio": cm / bm}

    rss_base_med = statistics.median(br)
    rss_cand_med = statistics.median(cr)
    return {
        "corpus": corpus,
        "threads": k,
        "arm_name": arm_for_threads(k),
        "class": "primary" if corpus in PRIMARY else "secondary",
        "wall_ratio": w_gm,
        "wall_ci95": [w_lo, w_hi],
        "wall_base_median": statistics.median(bw),
        "wall_cand_median": statistics.median(cw),
        "wall_paired_median": w_med,
        "wall_boot_ci95": [w_blo, w_bhi],
        "position_stratified": position_stratified_ci(by_pos),
        "rss_gm": r_gm,
        "rss_ci95": [r_lo, r_hi],
        "rss_base_median_kib": rss_base_med,
        "rss_cand_median_kib": rss_cand_med,
        "rss_delta_kib": rss_cand_med - rss_base_med,
        "cycles_per_ref": cpr_info,
    }


def decide(cells: dict[str, dict[str, Any]]) -> dict[str, Any]:
    """Frozen decision rule (registration §4 + rss-bound-calibration.md §5)."""
    findings: list[str] = []
    prim = [c for c in cells.values() if c["class"] == "primary"]
    gains = [c for c in prim if c["wall_ci95"][1] < 1.0]

    # Rule 1: primary gains on wikidata/1 (<= 0.960) and wikidata/8 (< 1.000)
    w1 = cells.get("wikidata/1")
    if w1 is None or w1["wall_ci95"][1] > WIKIDATA_1W_HI_MAX:
        hi = w1["wall_ci95"][1] if w1 else float("nan")
        findings.append(f"rule 1: wikidata/1 wall_ci95_hi={hi:.4f} > {WIKIDATA_1W_HI_MAX:.3f}")
    w8 = cells.get("wikidata/8")
    if w8 is not None and not (w8["wall_ci95"][1] < WIKIDATA_8W_HI_MAX):
        findings.append(
            f"rule 1: wikidata/8 wall_ci95_hi={w8['wall_ci95'][1]:.4f} >= {WIKIDATA_8W_HI_MAX:.3f}"
        )

    # Rule 2: no primary loss beyond noise
    for c in prim:
        if c["wall_ci95"][0] > 1.0:
            findings.append(
                f"rule 2: {c['corpus']}/{c['threads']} wall_ci95_lo={c['wall_ci95'][0]:.4f} > 1.000"
            )

    # Rule 3: zero guard regression (ci_lo <= 1.020) + PERFORMANCE-POLICY §2 rule 3
    traded: list[str] = []
    for c in cells.values():
        if c["corpus"] == "wikidata":
            continue
        name = f"{c['corpus']}/{c['threads']}"
        if c["wall_ci95"][0] > GUARD_CI_LO_MAX:
            findings.append(
                f"rule 3: guard {name} wall_ci95_lo={c['wall_ci95'][0]:.4f} > {GUARD_CI_LO_MAX:.3f}"
            )
        if c["class"] != "secondary" or c["wall_ratio"] <= SECONDARY_FREE:
            continue
        loss = c["wall_ratio"] - 1.0
        if c["wall_ratio"] > SECONDARY_TRADE:
            findings.append(f"rule 3: {name} wall_ratio={c['wall_ratio']:.4f} > {SECONDARY_TRADE}")
            continue
        paid = [
            g for g in gains if g["threads"] == c["threads"] and 1.0 - g["wall_ratio"] >= 2 * loss
        ]
        if not paid:
            findings.append(f"rule 3: {name} {c['wall_ratio']:.4f} without a 2x primary gain")
        else:
            traded.append(name)

    # Rule 4: calibrated zero-heap paired-GM peak-RSS bounds (rss-bound-calibration.md §5)
    for name, c in cells.items():
        rss_gm = c["rss_gm"]
        if rss_gm > RSS_HARD_MAX:
            findings.append(f"rule 4: {name} rss_gm={rss_gm:.4f} > {RSS_HARD_MAX:.3f} ceiling")
            continue
        if c["threads"] == 1:
            if rss_gm > RSS_1W_GM_MAX and c["rss_delta_kib"] > RSS_1W_DELTA_KIB_MAX:
                findings.append(
                    f"rule 4: {name} rss_gm={rss_gm:.4f} > {RSS_1W_GM_MAX:.3f} "
                    f"and delta={c['rss_delta_kib']:+.1f} KiB > +{RSS_1W_DELTA_KIB_MAX:.0f} KiB"
                )
        else:
            limit = RSS_MT_PRIMARY_GM_MAX if c["class"] == "primary" else RSS_MT_SECONDARY_GM_MAX
            if rss_gm > limit:
                findings.append(f"rule 4: {name} rss_gm={rss_gm:.4f} > {limit:.3f}")

    secondary_slower = sorted(
        f"{n} {c['wall_ratio']:.4f}"
        for n, c in cells.items()
        if c["class"] == "secondary" and c["wall_ratio"] > 1.0
    )
    return {
        "verdict": "STOP" if findings else "PASS",
        "findings": findings,
        "primary_gains": sorted(f"{g['corpus']}/{g['threads']}" for g in gains),
        "secondary_traded": traded,
        "secondary_slower_points": secondary_slower,
    }


def score(
    rows: list[dict[str, Any]],
    refs: dict[str, dict[str, Any]],
    rounds: int = ROUNDS,
    cells: tuple[tuple[str, int], ...] = CELLS,
    cand_exe: Path | str | None = None,
) -> dict[str, Any]:
    by_key, order = collect(rows, refs, rounds, cells, cand_exe=cand_exe)
    stats = {f"{c}/{k}": cell_stats(by_key, order, c, k, rounds) for c, k in cells}
    return {**decide(stats), "cells": stats}


def format_summary(summary: dict[str, Any]) -> str:
    lines = [f"{summary['verdict']}: {'; '.join(summary.get('findings') or ['rules 1-4 hold'])}"]
    for name, c in summary.get("cells", {}).items():
        lo, hi = c["wall_ci95"]
        rlo, rhi = c["rss_ci95"]
        lines.append(
            f"{name:<12s} {c['arm_name']:<18s} {c['class']:<9s} "
            f"base {c['wall_base_median']:.4f}s "
            f"wall {c['wall_ratio']:.4f} [{lo:.4f}, {hi:.4f}] "
            f"rss_gm {c['rss_gm']:.4f} [{rlo:.4f}, {rhi:.4f}] ({c['rss_delta_kib']:+.0f} KiB)"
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
    w_counts, g_counts = ((1, 2), (1, 2)) if smoke else (WIKIDATA_COUNTS, GUARD_COUNTS)
    guards = ("text", "runs") if smoke else GUARD_CORPORA
    cells = tuple(("wikidata", k) for k in w_counts) + tuple(
        (n, k) for n in guards for k in g_counts
    )
    settle, prespin = ("0", 0) if smoke else (SETTLE_S, PRESPIN_MS)
    save(
        out / "provenance.json",
        {
            **source,
            "smoke": smoke,
            "strict_i9": not smoke,
            "rounds": rounds,
            "settle_s": settle,
            "prespin_ms": prespin,
            "wikidata_counts": list(w_counts),
            "guard_corpora": list(guards),
            "guard_counts": list(g_counts),
        },
    )

    with tempfile.TemporaryDirectory(prefix="default-a5a6a-i9-", dir=out.parent) as td:
        tmp = Path(td)
        base_root = tmp / "base"
        subprocess.run(
            ["git", "worktree", "add", "-q", "--detach", str(base_root), BASE],
            cwd=ROOT,
            check=True,
        )
        try:
            env_clean = clean_build_env()
            cand_target = tmp / "target-cand"
            subprocess.run(
                ["cargo", "build", "--release", "--locked", "--example", "ab"],
                cwd=ROOT,
                check=True,
                env={**env_clean, "CARGO_TARGET_DIR": str(cand_target)},
            )
            cand_ab = tmp / "cand-ab"
            shutil.copy2(cand_target / "release/examples/ab", cand_ab)
            bins, _ = build_arms(
                out,
                tmp,
                root=base_root,
                base_features="",
                cand_features="",
                prebuilt_cand=cand_ab,
            )
            check_identity(out, bins)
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
            w_1t = tuple(k for k in w_counts if k == 1)
            w_mt = tuple(k for k in w_counts if k > 1)
            g_1t = tuple(k for k in g_counts if k == 1)
            g_mt = tuple(k for k in g_counts if k > 1)
            rows: list[dict[str, Any]] = []
            if w_1t:
                rows += run_ab_group(
                    bins["base_ab"],
                    bins["cand_ab"],
                    out / "wikidata_1t.jsonl",
                    arm_name="mibz2-workers-lazy",
                    counts=w_1t,
                    corpus_paths=[files["wikidata"]],
                    **common,
                )
            if w_mt:
                rows += run_ab_group(
                    bins["base_ab"],
                    bins["cand_ab"],
                    out / "wikidata_mt.jsonl",
                    arm_name="mibz2",
                    counts=w_mt,
                    corpus_paths=[files["wikidata"]],
                    **common,
                )
            if g_1t:
                rows += run_ab_group(
                    bins["base_ab"],
                    bins["cand_ab"],
                    out / "guards_1t.jsonl",
                    arm_name="mibz2-workers-lazy",
                    counts=g_1t,
                    corpus_paths=[files[n] for n in guards],
                    **common,
                )
            if g_mt:
                rows += run_ab_group(
                    bins["base_ab"],
                    bins["cand_ab"],
                    out / "guards_mt.jsonl",
                    arm_name="mibz2",
                    counts=g_mt,
                    corpus_paths=[files[n] for n in guards],
                    **common,
                )
            with (out / "runs.jsonl").open("x", encoding="utf-8") as fh:
                for row in rows:
                    fh.write(json.dumps(_sanitize_json(row), allow_nan=False) + "\n")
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
    """Re-score an archived run directory; VOID on any unregistered provenance or quota."""
    out = Path(out).resolve()
    try:
        prov = json.loads((out / "provenance.json").read_text(encoding="utf-8"))
        refs = json.loads((out / "refs.json").read_text(encoding="utf-8"))
        bins = json.loads((out / "binaries.json").read_text(encoding="utf-8"))
        ident = json.loads((out / "identity.json").read_text(encoding="utf-8"))
        facts = json.loads((out / "env-facts.json").read_text(encoding="utf-8"))
        rows = [json.loads(x) for x in (out / "runs.jsonl").read_text().splitlines() if x.strip()]
    except (OSError, json.JSONDecodeError) as err:
        return {"verdict": "VOID", "findings": [f"missing or corrupt archive artifact: {err}"]}

    try:
        check_no_quota(facts)
    except InvalidRun as err:
        return {"verdict": "VOID", "findings": [str(err)]}

    if not bins.get("distinct_binaries"):
        return {"verdict": "VOID", "findings": ["base and cand binaries are not distinct"]}
    cand_ident = ident.get("cand")
    if (
        not ident.get("hygiene_ok")
        or ident.get("base_has_slot8")
        or not isinstance(cand_ident, dict)
        or any(
            not isinstance(cand_ident.get(k), dict)
            or int(cand_ident[k].get("instructions", 0)) <= 0
            or int(cand_ident[k].get("vzeroupper", 1)) != 0
            or int(cand_ident[k].get("ymm", 1)) != 0
            for k in ("process_chunk_slot8", "take_thick", "push_slow")
        )
    ):
        return {"verdict": "VOID", "findings": ["disassembly identity or hygiene check failed"]}

    registered = (
        not prov.get("smoke")
        and prov.get("strict_i9") is True
        and int(prov.get("rounds", -1)) == ROUNDS
        and str(prov.get("settle_s")) == SETTLE_S
        and int(prov.get("prespin_ms", -1)) == PRESPIN_MS
        and prov.get("base") == BASE
        and tuple(prov.get("wikidata_counts", ())) == WIKIDATA_COUNTS
        and tuple(prov.get("guard_corpora", ())) == GUARD_CORPORA
        and tuple(prov.get("guard_counts", ())) == GUARD_COUNTS
        and tuple(sorted(prov.get("decoder_diff", ()))) == tuple(sorted(CANDIDATE_FILES))
    )
    if not registered:
        return {"verdict": "VOID", "findings": ["not the registered run"]}

    try:
        return score(rows, refs, rounds=ROUNDS, cells=CELLS, cand_exe=bins["cand"]["path"])
    except InvalidRun as err:
        return {"verdict": "VOID", "findings": [str(err)]}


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
        res = score_dir(out)
        print(format_summary(res), end="")
        return 1 if res["verdict"] == "VOID" else 0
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
