#!/usr/bin/env python3
"""Frozen C6 physical i9-10900K adoption run for `low-thread-open-unification` (`t = 1..3`
unified `OpenCells` on bounded 80 KiB four-lane emission vs shipped `Cells`/`EagerCells`).

Claim: frontier/claims/low-thread-open-unification.toml
Registration: docs/journal/2026-11-28-low-thread-open-unification/registration.md

Usage:
    python3 bench/low_thread_open_i9.py run OUT_DIR [--smoke] [--rounds N] [--settle S]
    python3 bench/low_thread_open_i9.py score OUT_DIR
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
    InvalidRun,
    bootstrap_median_ci,
    check_host_i9,
    output,
    position_stratified_ci,
    prepare_inputs,
    run_ab_group,
    sha256_file,
)
from mtf_fold import paired_ratio_ci  # noqa: E402

ROOT = BENCH_DIR.parent
REGISTRATION = ROOT / "docs/journal/2026-11-28-low-thread-open-unification/registration.md"

BASE = "cc2dfab6bcea4dea8fcfea4856980b979f5ba907"
DECODER_PATHS = ("src", "Cargo.toml", "Cargo.lock", "build.rs", "examples", "benches")
CANDIDATE_FILES = (
    "src/lib.rs",
    "src/open.rs",
    "src/parallel.rs",
    "src/read.rs",
)

PRIMARY_CORPORA = ("wikidata", "text")
SECONDARY_CORPORA = ("random", "records", "runs", "pattern", "onebyte")
ALL_CORPORA = PRIMARY_CORPORA + SECONDARY_CORPORA
GUARD_CORPORA = ("text", "random", "records", "runs", "pattern", "onebyte")
THREAD_COUNTS = (1, 2, 3)
ROUNDS = 12
SETTLE_S = "2"
PRESPIN_MS = 100
MAX_BUSY = "1.5"
DEFAULT_FEATURES = ""

# Re-frozen 30 November 2026 C6 stop-test thresholds
# (verbatim from docs/journal/2026-11-28-low-thread-open-unification/registration.md §3).
PRIMARY_LO95_MAX = 1.000
SECONDARY_WALL_MAX = 1.050
SECONDARY_LAYOUT_MAX = 1.100
SECONDARY_LIST_THRESHOLD = 1.000
WIKIDATA_RSS_MAX = 0.900
OTHER_RSS_MAX = 1.100
OTHER_RSS_LIST_THRESHOLD = 1.020

CELLS: tuple[tuple[str, int, str], ...] = tuple(
    (corpus, k, "mibz2") for corpus in ALL_CORPORA for k in THREAD_COUNTS
)

RUSTFLAGS_ENV_VARS = ("RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")
LANES_WALK_SYM = re.compile(r"open::lanes::Walk>::run::<4>$")
DECODE_SYM = re.compile(r"(?:^|::)mibz2::decode$")


def _sanitize_json(obj: Any) -> Any:
    """Recursively replace non-finite floats (NaN/Inf) with None before strict JSON writes."""
    if isinstance(obj, float):
        return obj if math.isfinite(obj) else None
    if isinstance(obj, dict):
        return {k: _sanitize_json(v) for k, v in obj.items()}
    if isinstance(obj, (list, tuple)):
        return [_sanitize_json(v) for v in obj]
    return obj


def save(path: Path, obj: Any) -> None:
    path.write_text(
        json.dumps(_sanitize_json(obj), indent=2, allow_nan=False) + "\n", encoding="utf-8"
    )


def _is_forbidden_build_env(key: str) -> bool:
    return (
        key in RUSTFLAGS_ENV_VARS
        or key.endswith("RUSTFLAGS")
        or key.startswith("CARGO_PROFILE_RELEASE_")
    )


def check_baseline_env(env: dict[str, str] | None = None) -> None:
    """Enforce baseline x86-64 codegen with no ambient RUSTFLAGS or CARGO_PROFILE_RELEASE_*."""
    cur = os.environ if env is None else env
    for key in sorted(cur):
        if _is_forbidden_build_env(key):
            val = cur.get(key, "").strip()
            if val:
                raise InvalidRun(f"non-empty {key}={val!r}; registered run requires baseline build")


def check_no_quota(facts: dict[str, Any]) -> None:
    """VOID under a CPU quota; accepts both scalar (`None`) and dict `ab env --facts/1` shapes."""
    if not isinstance(facts, dict) or "cpu_quota" not in facts:
        raise InvalidRun("registered run requires cpu_quota in env-facts.json")
    quota = facts["cpu_quota"]
    if quota is None:
        return
    if isinstance(quota, dict) and quota.get("state") == "unlimited" and quota.get("cpus") is None:
        return
    raise InvalidRun(f"registered run requires no CPU quota; cgroup quota is {quota!r}")


def check_source(
    root: Path = ROOT,
    base: str = BASE,
    *,
    require_clean: bool = True,
) -> dict[str, Any]:
    """Verify source provenance against `BASE`, working on shallow (`--depth 1`) checkouts too."""
    dirty = bool(output("git", "status", "--porcelain", "--untracked-files=no", cwd=root))
    if require_clean and dirty:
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
        if require_clean and not ancestry:
            raise InvalidRun(f"BASE {base} is not an ancestor of HEAD {head}")
    changed = output("git", "diff", "--name-only", base, head, "--", *DECODER_PATHS, cwd=root)
    changed_set = tuple(sorted(filter(None, changed.splitlines())))
    diff_matches = changed_set == tuple(sorted(CANDIDATE_FILES))
    if require_clean and not diff_matches:
        raise InvalidRun(f"decoder paths changed between BASE and HEAD: {changed_set}")
    return {
        "head": head,
        "base": base,
        "dirty": dirty,
        "decoder_diff": list(changed_set),
        "decoder_diff_matches": diff_matches,
        "shallow": shallow,
        "ancestry_checked": ancestry,
    }


def build_arms(
    out: Path,
    tmp: Path,
    *,
    base_root: Path,
    cand_root: Path = ROOT,
    features: str = DEFAULT_FEATURES,
    prebuilt_base: Path | None = None,
    prebuilt_cand: Path | None = None,
    prebuilt_windows: Path | None = None,
) -> tuple[dict[str, Path], dict[str, Any]]:
    """Build `base` and `cand` `ab` binaries into isolated `CARGO_TARGET_DIR`s and verify SHA-256."""
    clean_env = {k: v for k, v in os.environ.items() if not _is_forbidden_build_env(k)}
    feat_args = ["--features", features] if features.strip() else []
    bins: dict[str, Path] = {}

    if prebuilt_base is not None:
        bins["base_ab"] = Path(prebuilt_base).resolve()
    else:
        t_base = tmp / "target-base"
        cmd = ["cargo", "build", "--release", "--locked", *feat_args, "--example", "ab"]
        if prebuilt_windows is None:
            cmd.extend(["--example", "windows"])
        subprocess.run(
            cmd,
            cwd=base_root,
            check=True,
            env={**clean_env, "CARGO_TARGET_DIR": str(t_base)},
        )
        dst_base = tmp / "base-ab"
        shutil.copy2(t_base / "release/examples/ab", dst_base)
        bins["base_ab"] = dst_base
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
        subprocess.run(
            ["cargo", "build", "--release", "--locked", *feat_args, "--example", "ab"],
            cwd=cand_root,
            check=True,
            env={**clean_env, "CARGO_TARGET_DIR": str(t_cand)},
        )
        dst_cand = tmp / "cand-ab"
        shutil.copy2(t_cand / "release/examples/ab", dst_cand)
        bins["cand_ab"] = dst_cand

    base_sha = sha256_file(bins["base_ab"])
    cand_sha = sha256_file(bins["cand_ab"])
    distinct = base_sha != cand_sha
    external = {
        "base": prebuilt_base is not None,
        "cand": prebuilt_cand is not None,
        "windows": prebuilt_windows is not None,
    }
    meta: dict[str, Any] = {
        "features": features,
        "built_from_source": not any(external.values()),
        "external_binaries": external,
        "base": {
            "path": str(bins["base_ab"]),
            "sha256": base_sha,
            "source": "external" if prebuilt_base is not None else "built",
        },
        "cand": {
            "path": str(bins["cand_ab"]),
            "sha256": cand_sha,
            "source": "external" if prebuilt_cand is not None else "built",
        },
        "distinct_binaries": distinct,
    }
    if "windows" in bins:
        meta["windows"] = {
            "path": str(bins["windows"]),
            "sha256": sha256_file(bins["windows"]),
            "source": "external" if prebuilt_windows is not None else "built",
        }
    save(out / "binaries.json", meta)
    if not distinct:
        raise InvalidRun(
            f"VOID: base and cand ab binaries have identical SHA-256 ({base_sha}); "
            "candidate build did not differentiate from control"
        )
    return bins, meta


def _nm_symbol_pairs(exe: Path) -> list[tuple[str, str]]:
    """Return 1-to-1 `(mangled, demangled)` defined text symbol pairs in table order (`nm -p`/`-pC`)."""
    raw_lines = [ln for ln in output("nm", "-p", str(exe)).splitlines() if ln.strip()]
    dem_lines = [ln for ln in output("nm", "-pC", str(exe)).splitlines() if ln.strip()]
    if len(raw_lines) != len(dem_lines):
        raise InvalidRun(
            f"nm -p ({len(raw_lines)}) and nm -pC ({len(dem_lines)}) line counts differ for {exe.name}"
        )
    pairs: list[tuple[str, str]] = []
    for raw, dem in zip(raw_lines, dem_lines):
        rparts = raw.split(None, 2)
        dparts = dem.split(None, 2)
        if len(rparts) < 3 or len(dparts) < 3:
            continue
        if rparts[1].lower() not in ("t", "w"):
            continue
        pairs.append((rparts[2].strip(), dparts[2].strip()))
    return pairs


def _mnemonic_stats(asm: str) -> dict[str, int]:
    mnems = re.findall(r"^[ \t]+[0-9a-f]+:[ \t]+(\S+)", asm, flags=re.M)
    return {"instructions": len(mnems)}


def _disassemble_unique(
    exe: Path, pattern: re.Pattern[str], label: str
) -> tuple[str, str, str, dict[str, int]]:
    """Disassemble one unique symbol via mangled `objdump -d` (no `-C`) and fail closed on 0 insns."""
    pairs = _nm_symbol_pairs(exe)
    matched: dict[str, str] = {}
    for mangled, demangled in pairs:
        if pattern.search(mangled) or pattern.search(demangled):
            matched[mangled] = demangled
    if len(matched) != 1:
        raise InvalidRun(
            f"cannot uniquely identify {label} in {exe.name}: {sorted(matched.items())}"
        )
    mangled, demangled = next(iter(matched.items()))
    # GNU objdump `-dC --disassemble=<sym>` matches demangled names and returns 0 instructions on a
    # mangled symbol; pass the exact mangled symbol to `objdump -d` without `-C`.
    asm = output("objdump", "-d", "--no-show-raw-insn", f"--disassemble={mangled}", str(exe))
    stats = _mnemonic_stats(asm)
    if stats["instructions"] <= 0:
        raise InvalidRun(
            f"empty disassembly (0 instructions) for {label} ({mangled} / {demangled}) in {exe.name}"
        )
    return mangled, demangled, asm, stats


def _identity_info_ok(info: dict[str, Any]) -> bool:
    """Return True iff every checked symbol disassembled >0 instructions and routing differs."""
    if not isinstance(info, dict):
        return False
    base = info.get("base")
    cand = info.get("cand")
    if not isinstance(base, dict) or not isinstance(cand, dict):
        return False
    bl = base.get("lanes_walk")
    cl = cand.get("lanes_walk")
    if not isinstance(bl, dict) or not isinstance(cl, dict):
        return False
    return (
        int(bl.get("instructions", 0)) > 0
        and int(cl.get("instructions", 0)) > 0
        and bool(info.get("base_has_lanes_walk"))
        and bool(info.get("cand_has_lanes_walk"))
    )


def check_identity(out: Path, bins: dict[str, Path]) -> dict[str, Any]:
    """Verify non-empty bounded four-lane walk disassembly in both `base` and `cand` binaries."""
    base_sym, base_dem, base_asm, base_stats = _disassemble_unique(
        bins["base_ab"], LANES_WALK_SYM, "base open::lanes::walk_into_arena"
    )
    cand_sym, cand_dem, cand_asm, cand_stats = _disassemble_unique(
        bins["cand_ab"], LANES_WALK_SYM, "cand open::lanes::walk_into_arena"
    )
    (out / "lanes-walk-base.asm").write_text(base_asm + "\n", encoding="utf-8")
    (out / "lanes-walk-cand.asm").write_text(cand_asm + "\n", encoding="utf-8")

    info: dict[str, Any] = {
        "base": {
            "lanes_walk_sym": base_sym,
            "lanes_walk_demangled": base_dem,
            "lanes_walk": base_stats,
        },
        "cand": {
            "lanes_walk_sym": cand_sym,
            "lanes_walk_demangled": cand_dem,
            "lanes_walk": cand_stats,
        },
        "base_has_lanes_walk": base_stats["instructions"] > 0,
        "cand_has_lanes_walk": cand_stats["instructions"] > 0,
    }
    ok = _identity_info_ok(info)
    info["identity_ok"] = ok
    save(out / "identity.json", info)
    if not ok:
        raise InvalidRun(f"codegen identity check failed: {info}")
    return info


def split_arm(raw_arm: str, *, cand_exe: Path | str | None = None) -> tuple[str, str]:
    """Split `ab`'s `arm` column into `(arm_name, side)` where `side` is `'base'` or `'cand'`."""
    if "@" not in raw_arm:
        return raw_arm, "base"
    name, exe = raw_arm.split("@", 1)
    if cand_exe is not None and str(Path(exe)) != str(Path(cand_exe)):
        raise InvalidRun(f"unexpected candidate executable {exe!r}; expected {cand_exe!r}")
    return name, "cand"


def verify_parity(
    out: Path,
    bins: dict[str, Path],
    files: dict[str, Path],
    refs: dict[str, dict[str, Any]],
    cells: tuple[tuple[str, int, str], ...] = CELLS,
) -> None:
    """Untimed `AB_SHA256=1` parity check on every cell in both arms against C `libbzip2`."""
    env = {**os.environ, "AB_SHA256": "1"}
    with (out / "parity.jsonl").open("w", encoding="utf-8", buffering=1) as log:
        for corpus, k, arm_name in cells:
            ref = refs[corpus]
            for side, key in (("base", "base_ab"), ("cand", "cand_ab")):
                done = subprocess.run(
                    [str(bins[key]), "child", arm_name, str(k), str(files[corpus])],
                    capture_output=True,
                    text=True,
                    timeout=300,
                    env=env,
                )
                if done.returncode != 0:
                    raise InvalidRun(
                        f"parity child failed on {side}/{corpus}/{k}/{arm_name}: {done.stderr}"
                    )
                row = json.loads(done.stdout.strip())
                if row.get("err") not in (None, ""):
                    raise InvalidRun(
                        f"parity decoder error on {side}/{corpus}/{k}/{arm_name}: {row['err']}"
                    )
                if row.get("out") != ref["out"] or row.get("sha256") != ref["sha256"]:
                    raise InvalidRun(
                        f"parity mismatch against libbzip2 on {side}/{corpus}/{k}/{arm_name}"
                    )
                if not row.get("hash") or ref.setdefault("hash", row["hash"]) != row["hash"]:
                    raise InvalidRun(f"64-bit hash missing or differing on {corpus}/{k}/{arm_name}")
                log.write(
                    json.dumps(
                        {"side": side, "arm_name": arm_name, "corpus": corpus, "k": k, **row},
                        allow_nan=False,
                    )
                    + "\n"
                )


def cell_key(corpus: str, k: int, arm_name: str) -> str:
    return f"{corpus}/{k}/{arm_name}"


def _validate_refs(
    refs: dict[str, dict[str, Any]],
    cells: tuple[tuple[str, int, str], ...],
) -> None:
    """Require complete libbzip2 length, SHA-256, and 64-bit hash references for every cell corpus."""
    for corpus in sorted({c for c, _, _ in cells}):
        ref = refs.get(corpus)
        if not isinstance(ref, dict):
            raise InvalidRun(f"missing reference entry for corpus {corpus!r}")
        out_len = ref.get("out")
        if isinstance(out_len, bool) or not isinstance(out_len, int) or out_len <= 0:
            raise InvalidRun(f"invalid reference output length for corpus {corpus!r}")
        sha = ref.get("sha256")
        if not isinstance(sha, str) or not sha.strip():
            raise InvalidRun(f"missing reference sha256 for corpus {corpus!r}")
        h = ref.get("hash")
        if not isinstance(h, str) or not h.strip():
            raise InvalidRun(f"missing reference 64-bit hash for corpus {corpus!r}")


def check_parity_log(
    out: Path,
    refs: dict[str, dict[str, Any]],
    cells: tuple[tuple[str, int, str], ...] = CELLS,
) -> int:
    """Verify every untimed `AB_SHA256=1` parity row (2 * len(cells)) against corpus refs."""
    _validate_refs(refs, cells)
    parity_path = out / "parity.jsonl"
    if not parity_path.exists():
        raise InvalidRun("missing parity.jsonl (untimed AB_SHA256=1 parity log)")
    expected_cells = set(cells)
    seen: set[tuple[str, str, int, str]] = set()
    for lineno, raw in enumerate(parity_path.read_text(encoding="utf-8").splitlines(), start=1):
        if not raw.strip():
            continue
        row = json.loads(raw)
        if not isinstance(row, dict):
            raise InvalidRun(f"parity.jsonl line {lineno}: expected JSON object")
        side = row.get("side")
        corpus = row.get("corpus")
        k = row.get("k")
        arm_name = row.get("arm_name")
        if (
            side not in ("base", "cand")
            or not isinstance(corpus, str)
            or not isinstance(arm_name, str)
        ):
            raise InvalidRun(f"parity.jsonl line {lineno}: invalid side/corpus/arm_name")
        if isinstance(k, bool) or not isinstance(k, int):
            raise InvalidRun(f"parity.jsonl line {lineno}: invalid thread count k={k!r}")
        if (corpus, k, arm_name) not in expected_cells:
            raise InvalidRun(f"parity.jsonl line {lineno}: unexpected cell {(corpus, k, arm_name)}")
        key = (side, corpus, k, arm_name)
        if key in seen:
            raise InvalidRun(f"parity.jsonl line {lineno}: duplicate parity entry {key}")
        if row.get("err") not in (None, ""):
            raise InvalidRun(f"parity.jsonl line {lineno}: decoder error {row['err']!r} on {key}")
        ref = refs[corpus]
        if row.get("out") != ref["out"]:
            raise InvalidRun(f"parity.jsonl line {lineno}: output length mismatch on {key}")
        if not isinstance(row.get("sha256"), str) or row["sha256"] != ref["sha256"]:
            raise InvalidRun(f"parity.jsonl line {lineno}: SHA-256 mismatch on {key}")
        if not isinstance(row.get("hash"), str) or row["hash"] != ref["hash"]:
            raise InvalidRun(f"parity.jsonl line {lineno}: 64-bit hash mismatch on {key}")
        seen.add(key)
    need = len(cells) * 2
    if len(seen) != need:
        raise InvalidRun(f"incomplete parity.jsonl: {len(seen)} of {need} records")
    return len(seen)


def collect(
    rows: list[dict[str, Any]],
    refs: dict[str, dict[str, Any]],
    rounds: int,
    cells: tuple[tuple[str, int, str], ...],
    cand_exe: Path | str | None = None,
) -> tuple[
    dict[tuple[str, int, str, int, str], dict[str, Any]],
    dict[tuple[str, int, str, int], list[str]],
]:
    _validate_refs(refs, cells)
    expected = set(cells)
    by_key: dict[tuple[str, int, str, int, str], dict[str, Any]] = {}
    order: dict[tuple[str, int, str, int], list[str]] = {}
    for row in rows:
        corpus = str(row.get("corpus") or Path(str(row.get("file", ""))).stem)
        k, r = int(row["threads"]), int(row["round"])
        arm_name, side = split_arm(str(row["arm"]), cand_exe=cand_exe)
        key = (corpus, k, arm_name, r, side)
        if (corpus, k, arm_name) not in expected or not 0 <= r < rounds or key in by_key:
            raise InvalidRun(f"unexpected or duplicate sample {key}")
        ref = refs.get(corpus)
        if ref is None or row.get("err") not in (None, ""):
            raise InvalidRun(f"decoder error or missing reference on {key}")
        row_hash = row.get("hash")
        if row.get("out") != ref["out"] or not isinstance(row_hash, str) or row_hash != ref["hash"]:
            raise InvalidRun(f"output mismatch on {key}")
        for field in ("wall", "rss_kb", "cpu"):
            v = row.get(field)
            if not (isinstance(v, (int, float)) and math.isfinite(v) and v > 0):
                raise InvalidRun(f"invalid {field} on {key}")
        by_key[key] = row
        order.setdefault((corpus, k, arm_name, r), []).append(side)
    need = len(cells) * rounds * 2
    if len(by_key) != need:
        raise InvalidRun(f"incomplete grid: {len(by_key)} of {need} samples")
    return by_key, order


def cell_stats(
    by_key: dict[tuple[str, int, str, int, str], dict[str, Any]],
    order: dict[tuple[str, int, str, int], list[str]],
    corpus: str,
    k: int,
    arm_name: str,
    rounds: int,
) -> dict[str, Any]:
    pairs = [
        (by_key[(corpus, k, arm_name, r, "base")], by_key[(corpus, k, arm_name, r, "cand")])
        for r in range(rounds)
    ]
    bw = [float(b["wall"]) for b, _ in pairs]
    cw = [float(c["wall"]) for _, c in pairs]
    bc = [float(b["cpu"]) for b, _ in pairs]
    cc = [float(c["cpu"]) for _, c in pairs]
    br = [float(b["rss_kb"]) for b, _ in pairs]
    cr = [float(c["rss_kb"]) for _, c in pairs]

    ratio, lo, hi = paired_ratio_ci(cw, bw)
    if not all(math.isfinite(x) and x > 0 for x in (ratio, lo, hi)):
        raise InvalidRun(f"undefined wall confidence interval at {cell_key(corpus, k, arm_name)}")
    cpu_ratio, cpu_lo, cpu_hi = paired_ratio_ci(cc, bc)

    by_pos: dict[int, list[tuple[float, float]]] = {0: [], 1: []}
    for r, (b, c) in enumerate(zip(bw, cw, strict=True)):
        seq = order.get((corpus, k, arm_name, r), [])
        by_pos[1 if len(seq) == 2 and seq[1] == "cand" else 0].append((b, c))
    strat = position_stratified_ci(by_pos)
    rss_ratios = [c / b for b, c in zip(br, cr, strict=True)]
    rss_med, rss_lo, rss_hi = bootstrap_median_ci(rss_ratios)

    return {
        "corpus": corpus,
        "threads": k,
        "arm": arm_name,
        "tier": "primary" if corpus in PRIMARY_CORPORA else "secondary",
        "rounds": rounds,
        "wall_base_median": statistics.median(bw),
        "wall_cand_median": statistics.median(cw),
        "wall_ratio": ratio,
        "wall_ci95": [lo, hi],
        "wall_stratified": strat,
        "cpu_ratio": cpu_ratio,
        "cpu_ci95": [cpu_lo, cpu_hi],
        "rss_base_median_kb": statistics.median(br),
        "rss_cand_median_kb": statistics.median(cr),
        "rss_ratio_median": rss_med,
        "rss_ratio_ci95": [rss_lo, rss_hi],
    }


def score(
    rows: list[dict[str, Any]],
    refs: dict[str, dict[str, Any]],
    *,
    rounds: int = ROUNDS,
    cells: tuple[tuple[str, int, str], ...] = CELLS,
    cand_exe: Path | str | None = None,
    distinct_binaries: bool = True,
    host_ok: bool = True,
    quota_ok: bool = True,
    source_ok: bool = True,
    identity_ok: bool = True,
    parity_ok: bool = True,
    built_from_source: bool = True,
) -> dict[str, Any]:
    """Score a `low-thread-open-unification` C6 run under the frozen stop test."""
    by_key, order = collect(rows, refs, rounds, cells, cand_exe=cand_exe)
    stats = {cell_key(c, k, a): cell_stats(by_key, order, c, k, a, rounds) for c, k, a in cells}

    void_reasons: list[str] = []
    if not distinct_binaries:
        void_reasons.append("base and cand binaries had identical SHA-256")
    if not built_from_source:
        void_reasons.append("external or unverified prebuilt binaries used (diagnostic only)")
    if not host_ok:
        void_reasons.append("host is not unrestricted i9-10900K")
    if not quota_ok:
        void_reasons.append("CPU quota check failed")
    if not source_ok:
        void_reasons.append("source provenance check failed")
    if not identity_ok:
        void_reasons.append("codegen identity check failed")
    if not parity_ok:
        void_reasons.append("untimed AB_SHA256=1 parity verification failed")
    if void_reasons:
        return {
            "verdict": "VOID",
            "reason": "; ".join(void_reasons),
            "findings": void_reasons,
            "cells": stats,
        }

    findings: list[str] = []
    listed_secondary_above_1: list[str] = []
    layout_check_cells: list[str] = []
    listed_rss_above_102: list[str] = []

    # Rules 1 & 2: Primary corpora (wikidata & text at 1T, 2T, 3T).
    # Primary gain: wikidata wall faster beyond noise (hi95 < 1.000) at >= 1 of 1T..3T.
    # No primary loss: no wikidata or text cell slower beyond noise (lo95 > 1.000); no point bar.
    wiki_strict_wins = 0
    for corpus in PRIMARY_CORPORA:
        for k in THREAD_COUNTS:
            ck = cell_key(corpus, k, "mibz2")
            st = stats.get(ck)
            if st is None:
                findings.append(f"rule 2: missing primary cell {ck}")
                continue
            r = st["wall_ratio"]
            lo, hi = st["wall_ci95"]
            if lo > PRIMARY_LO95_MAX:
                findings.append(
                    f"rule 2: {ck} wall ratio {r:.4f} [{lo:.4f}, {hi:.4f}] slower beyond noise"
                )
            if corpus == "wikidata" and hi < 1.000:
                wiki_strict_wins += 1
    if wiki_strict_wins == 0:
        findings.append("rule 1: no wikidata cell (1T/2T/3T) achieved strict win (hi95 < 1.000)")

    # Rule 3: Secondary guard corpora (<= 1.050; list every point > 1.000;
    # (1.050, 1.100] fails single-run gate as layout-check eligible; > 1.100 hard STOP).
    for corpus in SECONDARY_CORPORA:
        for k in THREAD_COUNTS:
            ck = cell_key(corpus, k, "mibz2")
            st = stats.get(ck)
            if st is None:
                findings.append(f"rule 3: missing secondary cell {ck}")
                continue
            r = st["wall_ratio"]
            if r > SECONDARY_LIST_THRESHOLD:
                listed_secondary_above_1.append(f"{ck}={r:.4f}")
            if r > SECONDARY_LAYOUT_MAX:
                findings.append(
                    f"rule 3: {ck} wall ratio {r:.4f} > {SECONDARY_LAYOUT_MAX:.3f} (hard STOP)"
                )
            elif r > SECONDARY_WALL_MAX:
                layout_check_cells.append(ck)
                findings.append(
                    f"rule 3: {ck} wall ratio {r:.4f} in (1.050, 1.100] "
                    "(STOP; eligible for same-binary runtime-switch layout check)"
                )

    # Rule 4: Peak RSS (wikidata <= 0.900; all other cells <= 1.100, every cell > 1.020 listed).
    for ck, st in stats.items():
        rss = st["rss_ratio_median"]
        if st["corpus"] == "wikidata":
            if rss > WIKIDATA_RSS_MAX:
                findings.append(
                    f"rule 4: {ck} wikidata peak RSS ratio {rss:.4f} > {WIKIDATA_RSS_MAX:.3f}"
                )
        else:
            if rss > OTHER_RSS_LIST_THRESHOLD:
                listed_rss_above_102.append(f"{ck}={rss:.4f}")
            if rss > OTHER_RSS_MAX:
                findings.append(f"rule 4: {ck} peak RSS ratio {rss:.4f} > {OTHER_RSS_MAX:.3f}")

    extra = {
        "listed_secondary_above_1": listed_secondary_above_1,
        "layout_check_cells": layout_check_cells,
        "listed_rss_above_102": listed_rss_above_102,
    }
    if findings:
        return {
            "verdict": "STOP",
            "reason": "; ".join(findings),
            "findings": findings,
            **extra,
            "cells": stats,
        }
    return {
        "verdict": "PASS",
        "reason": "all frozen low-thread-open-unification stop-test criteria passed",
        "findings": [],
        **extra,
        "cells": stats,
    }


def format_summary(summary: dict[str, Any]) -> str:
    lines = [f"{summary['verdict']}: {summary['reason']}"]
    for ck, st in summary.get("cells", {}).items():
        lo, hi = st["wall_ci95"]
        lines.append(
            f"{ck:26s} {st['tier']:9s} base {st['wall_base_median']:7.4f}s "
            f"wall {st['wall_ratio']:.4f} [{lo:.4f}, {hi:.4f}] "
            f"rss {st['rss_ratio_median']:.4f}"
        )
    sec_list = summary.get("listed_secondary_above_1") or []
    rss_list = summary.get("listed_rss_above_102") or []
    layout_list = summary.get("layout_check_cells") or []
    if sec_list:
        lines.append("secondary wall > 1.000: " + ", ".join(sec_list))
    if layout_list:
        lines.append(
            "secondary in (1.050, 1.100] (layout-check eligible): " + ", ".join(layout_list)
        )
    if rss_list:
        lines.append("non-wikidata RSS > 1.020: " + ", ".join(rss_list))
    return "\n".join(lines) + "\n"


def _smoke_cells(guards: tuple[str, ...]) -> tuple[tuple[str, int, str], ...]:
    return tuple((c, k, "mibz2") for c in ("wikidata", *guards) for k in (1, 2))


def run(
    out: Path,
    *,
    smoke: bool = False,
    allow_any_host: bool = False,
    rounds: int | None = None,
    settle_s: str | None = None,
    prespin_ms: int | None = None,
    features: str = DEFAULT_FEATURES,
    prebuilt_base: Path | None = None,
    prebuilt_cand: Path | None = None,
    prebuilt_windows: Path | None = None,
) -> dict[str, Any]:
    out = out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    check_baseline_env()
    strict_i9 = not smoke and not allow_any_host
    external_binaries = {
        "base": prebuilt_base is not None,
        "cand": prebuilt_cand is not None,
        "windows": prebuilt_windows is not None,
    }
    built_from_source = not any(external_binaries.values())
    if not built_from_source and strict_i9:
        raise InvalidRun(
            "external prebuilt binaries (--base-ab/--cand-ab/--windows-exe) are diagnostic-only; "
            "pass --smoke or --allow-any-host (registered runs must build from BASE and HEAD)"
        )
    toolchain = output("rustc", "-Vv")
    if strict_i9 and not toolchain.startswith("rustc 1.99.1 "):
        raise InvalidRun(
            f"registered toolchain requires Rust 1.99.1; got {toolchain.splitlines()[0]}"
        )
    (out / "toolchain.txt").write_text(toolchain + "\n", encoding="utf-8")
    shutil.copyfile(REGISTRATION, out / "registration.md")

    source = check_source(require_clean=not smoke)
    host = check_host_i9(out, require_i9=strict_i9)

    eff_rounds = rounds if rounds is not None else (2 if smoke else ROUNDS)
    eff_settle = settle_s if settle_s is not None else ("0" if smoke else SETTLE_S)
    eff_prespin = prespin_ms if prespin_ms is not None else (0 if smoke else PRESPIN_MS)
    eff_guards = ("text", "random") if smoke else GUARD_CORPORA
    eff_cells = _smoke_cells(eff_guards) if smoke else CELLS

    save(
        out / "provenance.json",
        {
            **source,
            "smoke": smoke,
            "strict_i9": strict_i9,
            "built_from_source": built_from_source,
            "external_binaries": external_binaries,
            "features": features,
            "rounds": eff_rounds,
            "settle_s": eff_settle,
            "prespin_ms": eff_prespin,
            "cells": [list(c) for c in eff_cells],
        },
    )

    with tempfile.TemporaryDirectory(prefix="low-thread-open-i9-", dir=out.parent) as td:
        tmp = Path(td)
        base_root = tmp / "base"
        worktree_added = False
        if prebuilt_base is None or prebuilt_windows is None:
            subprocess.run(
                ["git", "worktree", "add", "-q", "--detach", str(base_root), BASE],
                cwd=ROOT,
                check=True,
            )
            worktree_added = True
        try:
            bins, bin_meta = build_arms(
                out,
                tmp,
                base_root=base_root,
                cand_root=ROOT,
                features=features,
                prebuilt_base=prebuilt_base,
                prebuilt_cand=prebuilt_cand,
                prebuilt_windows=prebuilt_windows,
            )
            ident = check_identity(out, bins)
            files, refs = prepare_inputs(
                out, tmp, bins, root=ROOT, smoke=smoke, guard_corpora=eff_guards
            )
            verify_parity(out, bins, files, refs, cells=eff_cells)
            check_parity_log(out, refs, cells=eff_cells)
            facts_txt = output(str(bins["base_ab"]), "env", "--facts")
            (out / "env-facts.json").write_text(facts_txt + "\n", encoding="utf-8")
            check_no_quota(json.loads(facts_txt))

            counts = tuple(sorted({k for _, k, _ in eff_cells}))
            corpus_order = list(dict.fromkeys(c for c, _, _ in eff_cells))
            all_rows = run_ab_group(
                bins["base_ab"],
                bins["cand_ab"],
                out / "runs.jsonl",
                arm_name="mibz2",
                counts=counts,
                corpus_paths=[files[c] for c in corpus_order],
                rounds=eff_rounds,
                pin_cpu=int(host["pin_cpu"]),
                prespin_ms=eff_prespin,
                settle_s=eff_settle,
                max_busy=MAX_BUSY,
                machine_state=not smoke,
            )
            save(out / "refs.json", refs)

            raw_summary = score(
                all_rows,
                refs,
                rounds=eff_rounds,
                cells=eff_cells,
                cand_exe=bins["cand_ab"],
                distinct_binaries=bin_meta["distinct_binaries"],
                host_ok=True,
                quota_ok=True,
                source_ok=not source["dirty"] and source["decoder_diff_matches"],
                identity_ok=bool(ident.get("identity_ok")),
                parity_ok=True,
                built_from_source=built_from_source,
            )
        finally:
            if worktree_added:
                subprocess.run(
                    ["git", "worktree", "remove", "--force", str(base_root)],
                    cwd=ROOT,
                    check=False,
                )

    registered = (
        not smoke
        and strict_i9
        and built_from_source
        and not features.strip()
        and eff_rounds == ROUNDS
        and str(eff_settle) == SETTLE_S
        and int(eff_prespin) == PRESPIN_MS
        and eff_cells == CELLS
        and not source["dirty"]
        and source["decoder_diff_matches"]
    )
    if not registered:
        summary = {
            **raw_summary,
            "diagnostic_verdict": raw_summary["verdict"],
            "verdict": "VOID",
            "reason": (
                "smoke/unregistered run (diagnostic only: "
                f"{raw_summary['verdict']}: {raw_summary['reason']})"
            ),
        }
    else:
        summary = raw_summary

    save(out / "summary.json", summary)
    txt = format_summary(summary)
    (out / "summary.txt").write_text(txt, encoding="utf-8")
    (out / "outcome.txt").write_text(
        f"{summary['verdict']}: {summary['reason']}\n", encoding="utf-8"
    )
    print(txt, end="")
    return summary


def score_dir(out: Path) -> dict[str, Any]:
    """Re-score an archived run directory, re-enforcing parity, binary, quota, identity, source, and smoke guards."""
    out = Path(out).resolve()
    prov = json.loads((out / "provenance.json").read_text(encoding="utf-8"))
    bins = json.loads((out / "binaries.json").read_text(encoding="utf-8"))
    refs = json.loads((out / "refs.json").read_text(encoding="utf-8"))
    rows = [
        json.loads(line)
        for line in (out / "runs.jsonl").read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    gate_errs: list[str] = []

    quota_ok = True
    facts_path = out / "env-facts.json"
    if not facts_path.exists():
        quota_ok = False
        gate_errs.append("missing env-facts.json")
    else:
        try:
            check_no_quota(json.loads(facts_path.read_text(encoding="utf-8")))
        except InvalidRun as exc:
            quota_ok = False
            gate_errs.append(str(exc))

    ident_path = out / "identity.json"
    if ident_path.exists():
        ident_data = json.loads(ident_path.read_text(encoding="utf-8"))
        identity_ok = bool(ident_data.get("identity_ok")) and _identity_info_ok(ident_data)
    else:
        identity_ok = False
        gate_errs.append("missing identity.json")

    cells = tuple((str(c), int(k), str(a)) for c, k, a in prov["cells"])
    rounds = int(prov["rounds"])

    parity_ok = True
    try:
        check_parity_log(out, refs, cells=cells)
    except (InvalidRun, KeyError, TypeError, ValueError, json.JSONDecodeError) as exc:
        parity_ok = False
        gate_errs.append(str(exc))

    base_meta = bins.get("base")
    cand_meta = bins.get("cand")
    win_meta = bins.get("windows")
    base_sha = base_meta.get("sha256") if isinstance(base_meta, dict) else None
    cand_sha = cand_meta.get("sha256") if isinstance(cand_meta, dict) else None
    distinct_binaries = (
        bool(bins.get("distinct_binaries", False))
        and isinstance(base_sha, str)
        and len(base_sha) == 64
        and isinstance(cand_sha, str)
        and len(cand_sha) == 64
        and base_sha != cand_sha
    )

    prov_ext = prov.get("external_binaries")
    bins_ext = bins.get("external_binaries")
    built_from_source = (
        prov.get("built_from_source") is True
        and bins.get("built_from_source") is True
        and isinstance(prov_ext, dict)
        and not any(bool(v) for v in prov_ext.values())
        and isinstance(bins_ext, dict)
        and not any(bool(v) for v in bins_ext.values())
        and isinstance(base_meta, dict)
        and base_meta.get("source") == "built"
        and isinstance(cand_meta, dict)
        and cand_meta.get("source") == "built"
        and (win_meta is None or (isinstance(win_meta, dict) and win_meta.get("source") == "built"))
    )
    if not built_from_source:
        gate_errs.append("external or unverified prebuilt binaries")

    decoder_diff = prov.get("decoder_diff")
    diff_matches_list = isinstance(decoder_diff, list) and tuple(sorted(decoder_diff)) == tuple(
        sorted(CANDIDATE_FILES)
    )
    source_ok = (
        prov.get("base") == BASE
        and isinstance(prov.get("head"), str)
        and len(prov["head"]) == 40
        and not prov.get("dirty", False)
        and bool(prov.get("decoder_diff_matches", False))
        and diff_matches_list
    )
    raw_summary = score(
        rows,
        refs,
        rounds=rounds,
        cells=cells,
        cand_exe=bins["cand"]["path"],
        distinct_binaries=distinct_binaries,
        host_ok=bool(prov.get("strict_i9", False)),
        quota_ok=quota_ok,
        source_ok=source_ok,
        identity_ok=identity_ok,
        parity_ok=parity_ok,
        built_from_source=built_from_source,
    )
    registered = (
        not prov.get("smoke", False)
        and prov.get("strict_i9") is True
        and built_from_source
        and not str(prov.get("features", "")).strip()
        and not str(bins.get("features", "")).strip()
        and rounds == ROUNDS
        and str(prov.get("settle_s")) == SETTLE_S
        and int(prov.get("prespin_ms", -1)) == PRESPIN_MS
        and cells == CELLS
        and source_ok
        and quota_ok
        and identity_ok
        and parity_ok
        and distinct_binaries
    )
    if not registered:
        extra = f" ({'; '.join(gate_errs)})" if gate_errs else ""
        summary = {
            **raw_summary,
            "diagnostic_verdict": raw_summary.get("verdict"),
            "verdict": "VOID",
            "reason": (
                f"not the registered run{extra}; diagnostic only: "
                f"{raw_summary['verdict']}: {raw_summary['reason']}"
            ),
        }
    else:
        summary = raw_summary

    save(out / "summary.json", summary)
    txt = format_summary(summary)
    (out / "summary.txt").write_text(txt, encoding="utf-8")
    (out / "outcome.txt").write_text(
        f"{summary['verdict']}: {summary['reason']}\n", encoding="utf-8"
    )
    print(txt, end="")
    return summary


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    p_run = sub.add_parser("run", help="Execute the C6 i9 adoption run (or --smoke)")
    p_run.add_argument("out", type=Path)
    p_run.add_argument("--smoke", action="store_true", help="Compact local VM smoke test (VOID)")
    p_run.add_argument("--allow-any-host", action="store_true", help="Allow non-i9 host (VOID)")
    p_run.add_argument("--rounds", type=int, default=None)
    p_run.add_argument("--settle", type=str, default=None)
    p_run.add_argument("--prespin-ms", type=int, default=None)
    p_run.add_argument("--features", type=str, default=DEFAULT_FEATURES)
    p_run.add_argument("--base-ab", type=Path, default=None)
    p_run.add_argument("--cand-ab", type=Path, default=None)
    p_run.add_argument("--windows-exe", type=Path, default=None)

    p_score = sub.add_parser("score", help="Re-score an archived run directory")
    p_score.add_argument("out", type=Path)
    return p


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    try:
        if args.cmd == "run":
            res = run(
                args.out,
                smoke=args.smoke,
                allow_any_host=args.allow_any_host,
                rounds=args.rounds,
                settle_s=args.settle,
                prespin_ms=args.prespin_ms,
                features=args.features,
                prebuilt_base=args.base_ab,
                prebuilt_cand=args.cand_ab,
                prebuilt_windows=args.windows_exe,
            )
            if args.smoke:
                return 0
            return 1 if res["verdict"] == "VOID" else 0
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
