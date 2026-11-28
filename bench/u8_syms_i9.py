#!/usr/bin/env python3
"""Frozen C6 physical i9-10900K adoption run for `u8-syms-handover-build` (`SymBuf`: `u8` + sparse
`pos256`) against its master control (`BASE = 60db3337`).

Claim: frontier/claims/u8-syms-handover-build.toml
Registration: docs/journal/2026-11-28-u8-syms-handover/registration.md

Usage:
    python3 bench/u8_syms_i9.py run OUT_DIR [--smoke] [--rounds N] [--settle S]
    python3 bench/u8_syms_i9.py score OUT_DIR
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
REGISTRATION = ROOT / "docs/journal/2026-11-28-u8-syms-handover/registration.md"

BASE = "60db33374e26c826573294f03c9bcd409a935f90"
DECODER_PATHS = ("src", "Cargo.toml", "Cargo.lock", "build.rs", "examples", "benches")
CANDIDATE_FILES = (
    "src/block.rs",
    "src/bwt.rs",
    "src/huff.rs",
    "src/lib.rs",
    "src/mtf.rs",
    "src/open.rs",
    "src/parallel.rs",
    "src/parallel/plateau_tests.rs",
    "src/parallel/unwind_tests.rs",
    "src/read.rs",
    "src/runs.rs",
    "src/runs/fold.rs",
    "src/runs/tests.rs",
    "src/scan_oracle.rs",
    "src/stream.rs",
)

WIKIDATA_COUNTS = (1, 4, 6, 8, 10)
WIKIDATA_PRIMARY_COUNTS = (6, 8)
WIKIDATA_PRIMARY_ARMS = ("mibz2", "mibz2-workers-lazy")
GUARD_CORPORA = ("text", "random", "records", "runs", "pattern", "onebyte")
GUARD_COUNTS = (1, 8)
ROUNDS = 12
SETTLE_S = "2"
PRESPIN_MS = 100
MAX_BUSY = "1.5"

# Frozen stop-test thresholds (verbatim from frontier/claims/u8-syms-handover-build.toml).
PRIMARY_STRONG_WALL_MAX = 0.985
PRIMARY_OTHER_WALL_MAX = 0.995
SCAN_CPU_MAX = 0.970
RSS_8T_MAX = 0.975
RSS_OTHER_MAX = 1.005
GUARD_WALL_MAX = 1.010

CELLS: tuple[tuple[str, int, str], ...] = (
    tuple(("wikidata", k, "mibz2") for k in WIKIDATA_COUNTS)
    + tuple(("wikidata", k, "mibz2-workers-lazy") for k in WIKIDATA_PRIMARY_COUNTS)
    + tuple((name, k, "mibz2") for name in GUARD_CORPORA for k in GUARD_COUNTS)
)

RUSTFLAGS_ENV_VARS = ("RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")
SCAN_CPU_RE = re.compile(r"(?:^|\s)mibz2-scan=([0-9]+(?:\.[0-9]+)?)")
BASE_BMI2_SYM = re.compile(r"decode_runs_bmi2(?:[^a-zA-Z0-9_]|$)")
CAND_BMI2_SYM = re.compile(r"decode_runs_compact_bmi2(?:[^a-zA-Z0-9_]|$)")
BASE_FRONT_SYM = re.compile(r"4runs10front_avx2(?:[^a-zA-Z0-9_]|$)|runs::front_avx2$")
CAND_FRONT_SYM = re.compile(r"4runs13front_avx2_u8(?:[^a-zA-Z0-9_]|$)|runs::front_avx2_u8$")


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
    prebuilt_base: Path | None = None,
    prebuilt_cand: Path | None = None,
    prebuilt_windows: Path | None = None,
) -> tuple[dict[str, Path], dict[str, Any]]:
    """Build `base` and `cand` `ab` binaries into isolated `CARGO_TARGET_DIR`s and verify SHA-256."""
    clean_env = {k: v for k, v in os.environ.items() if not _is_forbidden_build_env(k)}
    bins: dict[str, Path] = {}

    if prebuilt_base is not None:
        bins["base_ab"] = Path(prebuilt_base).resolve()
    else:
        t_base = tmp / "target-base"
        cmd = ["cargo", "build", "--release", "--locked", "--example", "ab"]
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
            ["cargo", "build", "--release", "--locked", "--example", "ab"],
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
    meta: dict[str, Any] = {
        "base": {"path": str(bins["base_ab"]), "sha256": base_sha},
        "cand": {"path": str(bins["cand_ab"]), "sha256": cand_sha},
        "distinct_binaries": distinct,
    }
    if "windows" in bins:
        meta["windows"] = {"path": str(bins["windows"]), "sha256": sha256_file(bins["windows"])}
    save(out / "binaries.json", meta)
    if not distinct:
        raise InvalidRun(
            f"VOID: base and cand ab binaries have identical SHA-256 ({base_sha}); "
            "candidate build did not differentiate from control"
        )
    return bins, meta


def _nm_symbol_pairs(exe: Path) -> list[tuple[str, str]]:
    """Return 1-to-1 `(mangled, demangled)` defined symbol pairs in table order (`nm -p` / `-pC`)."""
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
        sym_type = rparts[1]
        if sym_type.lower() not in ("t", "w"):
            continue
        pairs.append((rparts[2].strip(), dparts[2].strip()))
    return pairs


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
    # GNU objdump `-dC --disassemble=<sym>` matches against demangled names and emits 0 instructions
    # if given a mangled symbol; pass the exact mangled symbol to `objdump -d` without `-C`.
    asm = output("objdump", "-d", "--no-show-raw-insn", f"--disassemble={mangled}", str(exe))
    stats = _mnemonic_stats(asm)
    if stats["instructions"] <= 0:
        raise InvalidRun(
            f"empty disassembly (0 instructions) for {label} ({mangled} / {demangled}) in {exe.name}"
        )
    return mangled, demangled, asm, stats


def _mnemonic_stats(asm: str) -> dict[str, int]:
    mnems = re.findall(r"^\s+[0-9a-f]+:\s+(\S+)", asm, flags=re.M)
    return {
        "instructions": len(mnems),
        "vzeroupper": mnems.count("vzeroupper"),
        "shlx": mnems.count("shlx"),
        "shrx": mnems.count("shrx"),
        "vpermq": mnems.count("vpermq"),
        "vpack": sum(1 for m in mnems if m.startswith("vpack")),
        "vptest": mnems.count("vptest"),
    }


def _identity_info_ok(info: dict[str, Any]) -> bool:
    """Return True iff every expected symbol disassembled >0 instructions and meets codegen invariants."""
    if not isinstance(info, dict):
        return False
    base = info.get("base")
    cand = info.get("cand")
    if not isinstance(base, dict) or not isinstance(cand, dict):
        return False
    bb = base.get("decode_runs")
    bf = base.get("front")
    cb = cand.get("decode_runs")
    cf = cand.get("front")
    if not all(isinstance(s, dict) for s in (bb, bf, cb, cf)):
        return False
    return (
        int(bb.get("instructions", 0)) > 0
        and int(cb.get("instructions", 0)) > 0
        and int(bf.get("instructions", 0)) > 0
        and int(cf.get("instructions", 0)) > 0
        and int(cb.get("vzeroupper", -1)) == 0
        and int(cb.get("shlx", 0)) > 0
        and int(cb.get("shrx", 0)) > 0
        and int(cf.get("vpermq", -1)) == 0
        and int(cf.get("vpack", -1)) == 0
        and int(cf.get("vptest", -1)) == 0
        and (
            int(bf.get("vpermq", 0)) > 0
            or int(bf.get("vpack", 0)) > 0
            or int(bf.get("vptest", 0)) > 0
        )
    )


def check_identity(out: Path, bins: dict[str, Path]) -> dict[str, Any]:
    """Verify BMI2 `decode_runs_compact_bmi2` (0 vzeroupper) and `front_avx2_u8` (0 vpermq/vpack/vptest)."""
    base_bmi2_sym, base_bmi2_dem, base_bmi2_asm, base_bmi2_stats = _disassemble_unique(
        bins["base_ab"], BASE_BMI2_SYM, "base decode_runs_bmi2"
    )
    cand_bmi2_sym, cand_bmi2_dem, cand_bmi2_asm, cand_bmi2_stats = _disassemble_unique(
        bins["cand_ab"], CAND_BMI2_SYM, "cand decode_runs_compact_bmi2"
    )
    base_front_sym, base_front_dem, base_front_asm, base_front_stats = _disassemble_unique(
        bins["base_ab"], BASE_FRONT_SYM, "base front_avx2"
    )
    cand_front_sym, cand_front_dem, cand_front_asm, cand_front_stats = _disassemble_unique(
        bins["cand_ab"], CAND_FRONT_SYM, "cand front_avx2_u8"
    )

    (out / "decode-runs-bmi2-base.asm").write_text(base_bmi2_asm + "\n", encoding="utf-8")
    (out / "decode-runs-bmi2-cand.asm").write_text(cand_bmi2_asm + "\n", encoding="utf-8")
    (out / "front-avx2-base.asm").write_text(base_front_asm + "\n", encoding="utf-8")
    (out / "front-avx2-cand.asm").write_text(cand_front_asm + "\n", encoding="utf-8")

    info = {
        "base": {
            "decode_runs_sym": base_bmi2_sym,
            "decode_runs_demangled": base_bmi2_dem,
            "decode_runs": base_bmi2_stats,
            "front_sym": base_front_sym,
            "front_demangled": base_front_dem,
            "front": base_front_stats,
        },
        "cand": {
            "decode_runs_sym": cand_bmi2_sym,
            "decode_runs_demangled": cand_bmi2_dem,
            "decode_runs": cand_bmi2_stats,
            "front_sym": cand_front_sym,
            "front_demangled": cand_front_dem,
            "front": cand_front_stats,
        },
    }
    ok = _identity_info_ok(info)
    info["identity_ok"] = ok
    save(out / "identity.json", info)
    if not ok:
        raise InvalidRun(f"codegen identity check failed: {info}")
    return info


def parse_scan_cpu(thread_cpu: Any) -> float | None:
    """Extract `mibz2-scan=<seconds>` from `ab`'s `thread_cpu` field."""
    if not isinstance(thread_cpu, str):
        return None
    m = SCAN_CPU_RE.search(thread_cpu)
    if not m:
        return None
    val = float(m.group(1))
    return val if math.isfinite(val) and val > 0 else None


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
        if row.get("out") != ref["out"] or ("hash" in ref and row.get("hash") != ref["hash"]):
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
        (by_key[corpus, k, arm_name, r, "base"], by_key[corpus, k, arm_name, r, "cand"])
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
    med, blo, bhi = bootstrap_median_ci([c / b for b, c in zip(bw, cw, strict=True)])

    b_scan = [parse_scan_cpu(b.get("thread_cpu")) for b, _ in pairs]
    c_scan = [parse_scan_cpu(c.get("thread_cpu")) for _, c in pairs]
    scan_stats: dict[str, Any] = {
        "scan_cpu_ratio": None,
        "scan_cpu_ci95": None,
        "scan_cpu_base_median": None,
        "scan_cpu_cand_median": None,
    }
    if all(v is not None for v in b_scan) and all(v is not None for v in c_scan):
        bs = [float(v) for v in b_scan if v is not None]
        cs = [float(v) for v in c_scan if v is not None]
        sr, slo, shi = paired_ratio_ci(cs, bs)
        if all(math.isfinite(x) and x > 0 for x in (sr, slo, shi)):
            scan_stats = {
                "scan_cpu_ratio": sr,
                "scan_cpu_ci95": [slo, shi],
                "scan_cpu_base_median": statistics.median(bs),
                "scan_cpu_cand_median": statistics.median(cs),
            }

    is_primary = corpus == "wikidata" and k in WIKIDATA_PRIMARY_COUNTS
    cls = "primary" if is_primary else ("guard" if corpus in GUARD_CORPORA else "scaling")
    return {
        "corpus": corpus,
        "threads": k,
        "arm": arm_name,
        "class": cls,
        "wall_ratio": ratio,
        "wall_ci95": [lo, hi],
        "wall_base_median": statistics.median(bw),
        "wall_cand_median": statistics.median(cw),
        "wall_paired_median": med,
        "wall_boot_ci95": [blo, bhi],
        "position_stratified": position_stratified_ci(by_pos),
        "cpu_ratio": cpu_ratio,
        "cpu_ci95": [cpu_lo, cpu_hi],
        **scan_stats,
        "rss_ratio": statistics.median([c / b for b, c in zip(br, cr, strict=True)]),
        "rss_base_median_kib": statistics.median(br),
        "rss_cand_median_kib": statistics.median(cr),
    }


def decide(
    stats: dict[str, dict[str, Any]],
    *,
    distinct_binaries: bool = True,
    host_ok: bool = True,
    quota_ok: bool = True,
    source_ok: bool = True,
    identity_ok: bool = True,
) -> dict[str, Any]:
    """Frozen stop test (frontier/claims/u8-syms-handover-build.toml)."""
    void_reasons: list[str] = []
    if not distinct_binaries:
        void_reasons.append("base and cand binaries are not distinct")
    if not host_ok:
        void_reasons.append("host is not unrestricted i9-10900K")
    if not quota_ok:
        void_reasons.append("CPU quota check failed")
    if not source_ok:
        void_reasons.append("source provenance check failed")
    if not identity_ok:
        void_reasons.append("codegen identity check failed")
    if void_reasons:
        return {
            "verdict": "VOID",
            "reason": "; ".join(void_reasons),
            "findings": void_reasons,
        }

    findings: list[str] = []

    # 1. Primary wikidata-x4 6T & 8T across both mibz2 and mibz2-workers-lazy.
    for arm_name in WIKIDATA_PRIMARY_ARMS:
        k6 = stats.get(cell_key("wikidata", 6, arm_name))
        k8 = stats.get(cell_key("wikidata", 8, arm_name))
        if k6 is None or k8 is None:
            findings.append(f"rule 1: missing primary wikidata 6T/8T cells for {arm_name}")
            continue
        strong_6 = k6["wall_ratio"] <= PRIMARY_STRONG_WALL_MAX and k6["wall_ci95"][1] < 1.0
        strong_8 = k8["wall_ratio"] <= PRIMARY_STRONG_WALL_MAX and k8["wall_ci95"][1] < 1.0
        ok_pair = (strong_6 and k8["wall_ratio"] <= PRIMARY_OTHER_WALL_MAX) or (
            strong_8 and k6["wall_ratio"] <= PRIMARY_OTHER_WALL_MAX
        )
        if not ok_pair:
            findings.append(
                f"rule 1 ({arm_name}): wikidata 6T={k6['wall_ratio']:.4f} "
                f"[{k6['wall_ci95'][0]:.4f},{k6['wall_ci95'][1]:.4f}], "
                f"8T={k8['wall_ratio']:.4f} [{k8['wall_ci95'][0]:.4f},{k8['wall_ci95'][1]:.4f}] "
                f"missed <={PRIMARY_STRONG_WALL_MAX} (CI<1) / <={PRIMARY_OTHER_WALL_MAX}"
            )
        for k, cell in ((6, k6), (8, k8)):
            sr = cell.get("scan_cpu_ratio")
            if sr is None:
                findings.append(f"rule 1 ({arm_name}): missing mibz2-scan CPU at wikidata/{k}")
            elif sr > SCAN_CPU_MAX:
                findings.append(
                    f"rule 1 ({arm_name}): wikidata/{k} mibz2-scan CPU {sr:.4f} > {SCAN_CPU_MAX}"
                )

    # 2. Peak RSS (VmHWM): <= 0.975 at wikidata 8T, <= 1.005 on every other cell.
    for name, c in stats.items():
        bound = RSS_8T_MAX if (c["corpus"] == "wikidata" and c["threads"] == 8) else RSS_OTHER_MAX
        if c["rss_ratio"] > bound:
            findings.append(f"rule 2: {name} peak RSS ratio {c['rss_ratio']:.4f} > {bound}")

    # 3. Guard corpora: wall <= 1.010 across all guard cells.
    for name, c in stats.items():
        if c["class"] == "guard" and c["wall_ratio"] > GUARD_WALL_MAX:
            findings.append(
                f"rule 3: {name} guard wall ratio {c['wall_ratio']:.4f} > {GUARD_WALL_MAX}"
            )

    verdict = "STOP" if findings else "PASS"
    reason = "; ".join(findings) if findings else "all frozen stop-test criteria hold"
    return {
        "verdict": verdict,
        "reason": reason,
        "findings": findings,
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
) -> dict[str, Any]:
    by_key, order = collect(rows, refs, rounds, cells, cand_exe=cand_exe)
    stats = {
        cell_key(c, k, arm_name): cell_stats(by_key, order, c, k, arm_name, rounds)
        for c, k, arm_name in cells
    }
    decision = decide(
        stats,
        distinct_binaries=distinct_binaries,
        host_ok=host_ok,
        quota_ok=quota_ok,
        source_ok=source_ok,
        identity_ok=identity_ok,
    )
    return {**decision, "cells": stats}


def format_summary(summary: dict[str, Any]) -> str:
    lines = [f"{summary['verdict']}: {summary.get('reason', '')}"]
    for name, c in summary.get("cells", {}).items():
        lo, hi = c["wall_ci95"]
        scan = f" scan {c['scan_cpu_ratio']:.4f}" if c.get("scan_cpu_ratio") is not None else ""
        lines.append(
            f"{name:<32s} {c['class']:<8s} base {c['wall_base_median']:.4f}s "
            f"wall {c['wall_ratio']:.4f} [{lo:.4f}, {hi:.4f}]{scan} rss {c['rss_ratio']:.4f}"
        )
    return "\n".join(lines) + "\n"


def _smoke_cells(guards: tuple[str, ...]) -> tuple[tuple[str, int, str], ...]:
    return (
        ("wikidata", 1, "mibz2"),
        ("wikidata", 2, "mibz2"),
        ("wikidata", 2, "mibz2-workers-lazy"),
        *((name, k, "mibz2") for name in guards for k in (1, 2)),
    )


def run(
    out: Path,
    *,
    smoke: bool = False,
    allow_any_host: bool = False,
    rounds: int | None = None,
    settle_s: str | None = None,
    prespin_ms: int | None = None,
    prebuilt_base: Path | None = None,
    prebuilt_cand: Path | None = None,
    prebuilt_windows: Path | None = None,
) -> dict[str, Any]:
    out = out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    check_baseline_env()
    strict_i9 = not smoke and not allow_any_host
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
            "rounds": eff_rounds,
            "settle_s": eff_settle,
            "prespin_ms": eff_prespin,
            "cells": [list(c) for c in eff_cells],
        },
    )

    with tempfile.TemporaryDirectory(prefix="u8-syms-i9-", dir=out.parent) as td:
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
                prebuilt_base=prebuilt_base,
                prebuilt_cand=prebuilt_cand,
                prebuilt_windows=prebuilt_windows,
            )
            ident = check_identity(out, bins)
            files, refs = prepare_inputs(
                out, tmp, bins, root=ROOT, smoke=smoke, guard_corpora=eff_guards
            )
            verify_parity(out, bins, files, refs, cells=eff_cells)
            facts_txt = output(str(bins["base_ab"]), "env", "--facts")
            (out / "env-facts.json").write_text(facts_txt + "\n", encoding="utf-8")
            check_no_quota(json.loads(facts_txt))

            common = dict(
                rounds=eff_rounds,
                pin_cpu=int(host["pin_cpu"]),
                prespin_ms=eff_prespin,
                settle_s=eff_settle,
                max_busy=MAX_BUSY,
                machine_state=not smoke,
            )
            all_rows: list[dict[str, Any]] = []
            wiki_default_k = tuple(k for c, k, a in eff_cells if c == "wikidata" and a == "mibz2")
            wiki_lazy_k = tuple(
                k for c, k, a in eff_cells if c == "wikidata" and a == "mibz2-workers-lazy"
            )
            guard_k = tuple(sorted({k for c, k, _ in eff_cells if c in eff_guards}))

            if wiki_default_k:
                all_rows.extend(
                    run_ab_group(
                        bins["base_ab"],
                        bins["cand_ab"],
                        out / "wikidata_default.jsonl",
                        arm_name="mibz2",
                        counts=wiki_default_k,
                        corpus_paths=[files["wikidata"]],
                        **common,
                    )
                )
            if wiki_lazy_k:
                all_rows.extend(
                    run_ab_group(
                        bins["base_ab"],
                        bins["cand_ab"],
                        out / "wikidata_lazy.jsonl",
                        arm_name="mibz2-workers-lazy",
                        counts=wiki_lazy_k,
                        corpus_paths=[files["wikidata"]],
                        **common,
                    )
                )
            if guard_k:
                all_rows.extend(
                    run_ab_group(
                        bins["base_ab"],
                        bins["cand_ab"],
                        out / "guards.jsonl",
                        arm_name="mibz2",
                        counts=guard_k,
                        corpus_paths=[files[n] for n in eff_guards],
                        **common,
                    )
                )

            with (out / "runs.jsonl").open("w", encoding="utf-8") as fh:
                for row in all_rows:
                    fh.write(json.dumps(row, allow_nan=False) + "\n")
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
    """Re-score an archived run directory, re-enforcing quota, binary, source, and smoke guards."""
    out = Path(out).resolve()
    prov = json.loads((out / "provenance.json").read_text(encoding="utf-8"))
    bins = json.loads((out / "binaries.json").read_text(encoding="utf-8"))
    refs = json.loads((out / "refs.json").read_text(encoding="utf-8"))
    rows = [
        json.loads(line)
        for line in (out / "runs.jsonl").read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]
    quota_ok = True
    quota_err = ""
    facts_path = out / "env-facts.json"
    if not facts_path.exists():
        quota_ok = False
        quota_err = "missing env-facts.json"
    else:
        try:
            check_no_quota(json.loads(facts_path.read_text(encoding="utf-8")))
        except InvalidRun as exc:
            quota_ok = False
            quota_err = str(exc)

    ident_path = out / "identity.json"
    if ident_path.exists():
        ident_data = json.loads(ident_path.read_text(encoding="utf-8"))
        identity_ok = bool(ident_data.get("identity_ok")) and _identity_info_ok(ident_data)
    else:
        identity_ok = False

    cells = tuple((str(c), int(k), str(a)) for c, k, a in prov["cells"])
    rounds = int(prov["rounds"])
    source_ok = (
        prov.get("base") == BASE
        and not prov.get("dirty", False)
        and bool(prov.get("decoder_diff_matches", False))
    )
    raw_summary = score(
        rows,
        refs,
        rounds=rounds,
        cells=cells,
        cand_exe=bins["cand"]["path"],
        distinct_binaries=bool(bins.get("distinct_binaries", False)),
        host_ok=bool(prov.get("strict_i9", False)),
        quota_ok=quota_ok,
        source_ok=source_ok,
        identity_ok=identity_ok,
    )
    registered = (
        not prov.get("smoke", False)
        and prov.get("strict_i9") is True
        and rounds == ROUNDS
        and str(prov.get("settle_s")) == SETTLE_S
        and int(prov.get("prespin_ms", -1)) == PRESPIN_MS
        and cells == CELLS
        and source_ok
        and quota_ok
        and identity_ok
        and bool(bins.get("distinct_binaries", False))
    )
    if not registered:
        extra = f" ({quota_err})" if quota_err else ""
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
