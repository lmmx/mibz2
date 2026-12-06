#!/usr/bin/env python3
"""Frozen C6 physical i9 adoption run for the ported A6b endpoint (six-word nodes named by
arena offset, a 1 KiB per-byte dictionary and a 512 B long-word pair cache).

Compares candidate HEAD (`BASE` + `src/open.rs` + `src/open/endpoint.rs`) against `BASE` (the
master merge base, whose endpoint is `induced_with::<Narrow>`) using isolated
`CARGO_TARGET_DIR`s, paired alternating `ab run` fresh processes, exact C libbzip2 SHA-256
parity, non-vacuous `nm -p`/`nm -pC` + `objdump -d` codegen identity, a per-corpus census of
the blocks the Open kernel takes (built at `BASE` with `--features census`), and the frozen
decision rules in `docs/journal/2026-12-06-a6b-aos6-perch-port/registration.md`. The harness is
#1795's (`bench/a6b_overlay_dict_i9.py` on `build/a6b-overlay-dict-rescue`, 2a9ba07b) with the
base, the identity symbols and rule 3 changed, as the claim's stop test prescribes.

Claim: frontier/claims/a6b-overlay-dict-route-scoped-rescue.toml
Registration: docs/journal/2026-12-06-a6b-aos6-perch-port/registration.md

Usage:
    python3 bench/a6b_aos6_perch_i9.py run OUT_DIR [--smoke] [--allow-any-host]
    python3 bench/a6b_aos6_perch_i9.py score OUT_DIR
"""

from __future__ import annotations

import argparse
import hashlib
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
)
from mtf_fold import paired_ratio_ci  # noqa: E402
from station_ledger import parse_thread_cpu  # noqa: E402

ROOT = BENCH_DIR.parent
REGISTRATION = ROOT / "docs/journal/2026-12-06-a6b-aos6-perch-port/registration.md"

# The candidate PR's master merge base: frozen with the registration, before any data.
BASE = "12177e9bfb1fa693dd2c1ffcbf2bba29dcdb3d15"
DECODER_PATHS = ("src", "Cargo.toml", "Cargo.lock", "build.rs", "examples", "benches")
CANDIDATE_FILES = ("src/open.rs", "src/open/endpoint.rs")

# Exact demangled Rust symbols audited via nm -p / nm -pC 1-to-1 pairing + objdump -d. The
# candidate must contain both eliminations with instructions > 0 and no `endpoint::Narrow`
# symbol; the base (master) must contain `induced_with::<Narrow>` with instructions > 0 and
# neither candidate elimination.
NARROW_NS = "mibz2::open::endpoint::Narrow"
BASE_NARROW_SYMBOL = "<mibz2::open::Kernel>::induced_with::<mibz2::open::endpoint::Narrow>"
ELIM_PLAIN_SYMBOL = "<mibz2::open::endpoint::Elim>::eliminate::<false>"
ELIM_SPIRALS_SYMBOL = "<mibz2::open::endpoint::Elim>::eliminate::<true>"
CAND_SYMBOLS = {
    "eliminate_plain": ELIM_PLAIN_SYMBOL,
    "eliminate_spirals": ELIM_SPIRALS_SYMBOL,
}
BASE_SYMBOLS = {"induced_with_narrow": BASE_NARROW_SYMBOL}
WORKER_THREAD_RE = re.compile(r"\bmibz2-(\d+)=([0-9]+(?:\.[0-9]+)?)")

LAZY_ARM = "mibz2-workers-lazy"
DEFAULT_ARM = "mibz2"

LAZY_WIKIDATA_COUNTS = (1, 8)
DEFAULT_WIKIDATA_COUNTS = (1, 4, 6, 8, 10)
GUARD_COUNTS = (1, 8)

ROUNDS = 12
SETTLE_S = "2"
PRESPIN_MS = 100
MAX_BUSY = "1.5"
FEATURES = ""

# Frozen decision constants: #1795's rules 1 and 2 unchanged (claim
# `a6b-overlay-dict-route-scoped-rescue` stop test), rule 3 route-scoped.
# Speed
LAZY1_WALL_MAX, LAZY1_WALL_HI = 0.970, 0.990
WIKI6_WALL_MAX, WIKI6_WALL_HI = 0.980, 0.995
WIKI8_CPU_MAX, WIKI8_CPU_HI = 0.975, 0.995
WIKI8_WALL_MAX = 1.000
WIKI8_WALL_MAX_WORKER_BOUND = 0.985
# Calibrated RSS
RSS_K1_GM_MAX = 1.005
RSS_K1_DELTA_KIB = 256.0
RSS_LAZY1_FLOOR_KIB = 512.0
RSS_LAZY1_GM_MAX = 1.020
RSS_MULTI_GM_MAX = 1.030
RSS_MULTI_GM_MAX_HIGH_VAR = 1.050
HIGH_VARIANCE_GUARDS = ("random", "records", "pattern")
# Guards (rule 3): a cell whose measured route reaches the Open kernel keeps #1795's bar; a
# cell that reaches none (a layout sentinel) fails only past both sentinel bars
GUARD_WALL_MAX = 1.010
SENTINEL_WALL_LO_MAX = 1.000
SENTINEL_WALL_GM_MAX = 1.020

CELLS: tuple[tuple[str, str, int], ...] = (
    tuple((LAZY_ARM, "wikidata", k) for k in LAZY_WIKIDATA_COUNTS)
    + tuple((DEFAULT_ARM, "wikidata", k) for k in DEFAULT_WIKIDATA_COUNTS)
    + tuple((DEFAULT_ARM, name, k) for name in GUARD_CORPORA for k in GUARD_COUNTS)
)


def _sanitize_json(obj: Any) -> Any:
    if isinstance(obj, float) and not math.isfinite(obj):
        raise InvalidRun(f"non-finite float in JSON payload: {obj!r}")
    if isinstance(obj, dict):
        return {k: _sanitize_json(v) for k, v in obj.items()}
    if isinstance(obj, (list, tuple)):
        return [_sanitize_json(v) for v in obj]
    return obj


def save_strict(path: Path, data: Any) -> None:
    """Write formatted JSON failing closed on NaN/Infinity."""
    path.write_text(
        json.dumps(_sanitize_json(data), indent=2, allow_nan=False) + "\n",
        encoding="utf-8",
    )


def file_sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        while chunk := fh.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


def check_baseline_env_strict(env: dict[str, str] | None = None) -> None:
    """Enforce baseline x86-64 codegen with no RUSTFLAGS or CARGO_PROFILE_RELEASE_* overrides."""
    cur = os.environ if env is None else env
    check_baseline_env(cur)
    for var, val in sorted(cur.items()):
        if (var.startswith("CARGO_PROFILE_RELEASE_") or var.endswith("RUSTFLAGS")) and val.strip():
            raise InvalidRun(f"non-empty {var}={val!r}; registered run forbids build overrides")


def check_source(root: Path = ROOT, base: str = BASE) -> dict[str, Any]:
    """VOID unless HEAD is BASE plus exactly CANDIDATE_FILES under every decoder path."""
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


def pair_nm_symbols(exe: Path) -> list[tuple[str, str]]:
    """Pair `nm -p` (mangled) and `nm -pC` (demangled) 1-to-1 for exact non-vacuous lookup."""
    raw_lines = output("nm", "-p", str(exe)).splitlines()
    dem_lines = output("nm", "-pC", str(exe)).splitlines()
    if len(raw_lines) != len(dem_lines):
        raise InvalidRun(
            f"nm -p ({len(raw_lines)}) and nm -pC ({len(dem_lines)}) line counts differ on {exe}"
        )
    pairs: list[tuple[str, str]] = []
    for raw, dem in zip(raw_lines, dem_lines, strict=True):
        rp = raw.split(" ", 2)
        dp = dem.split(" ", 2)
        if len(rp) == 3 and len(dp) == 3:
            pairs.append((rp[2], dp[2]))
    return pairs


def disassemble_symbol(exe: Path, pairs: list[tuple[str, str]], target: str) -> dict[str, Any]:
    """Disassemble exact demangled symbol via mangled name; fail closed if instructions <= 0."""
    mangled = [m for m, d in pairs if d == target]
    if len(mangled) != 1:
        raise InvalidRun(f"expected 1 match for {target} in {exe.name}, found {len(mangled)}")
    asm = output("objdump", "-d", "--no-show-raw-insn", f"--disassemble={mangled[0]}", str(exe))
    mnems = re.findall(r"^\s+[0-9a-f]+:\s+(\S+)", asm, flags=re.M)
    if len(mnems) <= 0:
        raise InvalidRun(f"vacuous disassembly (0 instructions) for {target} ({mangled[0]})")
    rsp_refs = len(re.findall(r"\(%rsp\)", asm))
    bc_calls = len(re.findall(r"panic_bounds_check|slice_end_index", asm))
    return {
        "mangled": mangled[0],
        "demangled": target,
        "instructions": len(mnems),
        "rsp_refs": rsp_refs,
        "bounds_checks": bc_calls,
        "vzeroupper": mnems.count("vzeroupper"),
        "asm": asm,
    }


def check_identity(out: Path, bins: dict[str, Path]) -> tuple[dict[str, Any], dict[str, Any]]:
    """Verify distinct binaries and non-vacuous objdump codegen identity on base and cand.

    The candidate must carry every `CAND_SYMBOLS` entry with instructions > 0 and no symbol
    under `endpoint::Narrow`; the base (master) must carry `BASE_SYMBOLS` with instructions > 0
    and no `CAND_SYMBOLS` entry.
    """
    base_sha = file_sha256(bins["base_ab"])
    cand_sha = file_sha256(bins["cand_ab"])
    distinct = base_sha != cand_sha
    bin_meta = {
        "base": {"path": str(bins["base_ab"]), "sha256": base_sha},
        "cand": {"path": str(bins["cand_ab"]), "sha256": cand_sha},
        "distinct_binaries": distinct,
    }
    save_strict(out / "binaries.json", bin_meta)
    if not distinct:
        raise InvalidRun(f"base and cand binaries are identical (sha256 {base_sha})")

    base_pairs = pair_nm_symbols(bins["base_ab"])
    base_cand_syms = sorted({d for _, d in base_pairs if d in CAND_SYMBOLS.values()})
    if base_cand_syms:
        raise InvalidRun(f"base binary unexpectedly contains {base_cand_syms[0]}")
    base: dict[str, Any] = {"candidate_symbol_count": 0}
    for name, sym in BASE_SYMBOLS.items():
        info = disassemble_symbol(bins["base_ab"], base_pairs, sym)
        (out / f"{name}-base.asm").write_text(info.pop("asm") + "\n", encoding="utf-8")
        base[name] = info
    cand_pairs = pair_nm_symbols(bins["cand_ab"])
    cand_narrow = sorted({d for _, d in cand_pairs if NARROW_NS in d})
    if cand_narrow:
        raise InvalidRun(
            f"candidate binary still contains {len(cand_narrow)} Narrow symbols, e.g. {cand_narrow[0]}"
        )
    cand: dict[str, Any] = {"narrow_symbol_count": 0}
    for name, sym in CAND_SYMBOLS.items():
        info = disassemble_symbol(bins["cand_ab"], cand_pairs, sym)
        (out / f"{name}-cand.asm").write_text(info.pop("asm") + "\n", encoding="utf-8")
        cand[name] = info
    identity: dict[str, Any] = {"base": base, "cand": cand}
    save_strict(out / "identity.json", identity)
    return bin_meta, identity


def validate_identity_record(identity: dict[str, Any]) -> str | None:
    """Validate archived identity.json: each side non-vacuous on its own symbols, neither
    carrying the other's."""
    base_e = identity.get("base")
    cand_e = identity.get("cand")
    if not isinstance(base_e, dict) or not isinstance(cand_e, dict):
        return "identity.json missing base or cand entry"
    if base_e.get("candidate_symbol_count") != 0:
        return "identity.json shows candidate eliminations in the base binary"
    if cand_e.get("narrow_symbol_count") != 0:
        return "identity.json shows Narrow symbols in the candidate binary"
    for side, entry, names in (("base", base_e, BASE_SYMBOLS), ("cand", cand_e, CAND_SYMBOLS)):
        for name in names:
            rec = entry.get(name)
            if not isinstance(rec, dict) or int(rec.get("instructions", 0)) <= 0:
                return f"identity.json missing/vacuous {side}.{name}"
    return None


CENSUS_LINE_RE = re.compile(r"census: (\d+) bytes, (\d+) open blocks")


def run_census(out: Path, base_root: Path, tmp: Path, files: dict[str, Path]) -> dict[str, Any]:
    """The blocks the Open kernel takes in each corpus, at `BASE` (`examples/census --features
    census`: production's lazy worker; admission depends on the block, not the driver).

    Writes census/<corpus>.tsv and census.json; the count is the TSV's data lines, and must
    agree with the tool's own summary line.
    """
    target = tmp / "target-census"
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "--features", "census", "--example", "census"],
        cwd=base_root,
        check=True,
        env={
            **{
                k: v
                for k, v in os.environ.items()
                if not k.endswith("RUSTFLAGS") and not k.startswith("CARGO_PROFILE_RELEASE_")
            },
            "CARGO_TARGET_DIR": str(target),
        },
    )
    exe = target / "release/examples/census"
    (out / "census").mkdir(exist_ok=True)
    census: dict[str, Any] = {"base": BASE, "exe_sha256": file_sha256(exe), "corpora": {}}
    for corpus, path in files.items():
        tsv = out / "census" / f"{corpus}.tsv"
        done = subprocess.run(
            [str(exe), str(path), str(tsv)], capture_output=True, text=True, timeout=1800
        )
        line = (done.stdout + done.stderr).strip()
        m = CENSUS_LINE_RE.search(line)
        if done.returncode != 0:
            raise InvalidRun(f"census of {corpus} failed (exit {done.returncode}): {line!r}")
        rows = [r for r in tsv.read_text(encoding="utf-8").splitlines()[1:] if r.strip()]
        if m is None or int(m.group(2)) != len(rows):
            raise InvalidRun(f"census of {corpus} is inconsistent: {line!r}, {len(rows)} rows")
        census["corpora"][corpus] = {"open_blocks": len(rows), "out_bytes": int(m.group(1))}
    save_strict(out / "census.json", census)
    return census


def parse_worker_thread_cpu(row: dict[str, Any]) -> float | None:
    """Sum `mibz2-<n>=<sec>` entries from `thread_cpu` when present and positive."""
    raw = str(row.get("thread_cpu") or "")
    vals = [float(m.group(2)) for m in WORKER_THREAD_RE.finditer(raw)]
    total = sum(vals)
    return total if total > 0.0 else None


def verify_parity(
    out: Path,
    bins: dict[str, Path],
    files: dict[str, Path],
    refs: dict[str, dict[str, Any]],
    cells: tuple[tuple[str, str, int], ...] = CELLS,
) -> None:
    """Untimed AB_SHA256=1 `ab child` on every cell, both arms, verified against C libbzip2."""
    env = {**os.environ, "AB_SHA256": "1"}
    with (out / "parity.jsonl").open("w", encoding="utf-8", buffering=1) as log:
        for arm_mode, corpus, k in cells:
            ref = refs[corpus]
            for side, key in (("base", "base_ab"), ("cand", "cand_ab")):
                done = subprocess.run(
                    [str(bins[key]), "child", arm_mode, str(k), str(files[corpus])],
                    capture_output=True,
                    text=True,
                    timeout=300,
                    env=env,
                )
                if done.returncode != 0:
                    raise InvalidRun(f"parity child failed on {side}/{arm_mode}/{corpus}/{k}")
                row = json.loads(done.stdout.strip())
                if row.get("err") not in (None, ""):
                    raise InvalidRun(f"parity decoder error on {side}/{arm_mode}/{corpus}/{k}")
                if row.get("out") != ref["out"] or row.get("sha256") != ref["sha256"]:
                    raise InvalidRun(
                        f"parity mismatch against libbzip2 on {side}/{arm_mode}/{corpus}/{k}"
                    )
                if not row.get("hash") or ref.setdefault("hash", row["hash"]) != row["hash"]:
                    raise InvalidRun(f"64-bit hash missing or differing on {arm_mode}/{corpus}/{k}")
                log.write(
                    json.dumps(
                        _sanitize_json(
                            {"side": side, "arm_mode": arm_mode, "corpus": corpus, "k": k, **row}
                        ),
                        allow_nan=False,
                    )
                    + "\n"
                )


def _row_arm_mode(row: dict[str, Any]) -> str:
    explicit = row.get("arm_mode")
    if explicit:
        return str(explicit)
    raw = str(row.get("arm", ""))
    return raw.split("@", 1)[0]


def collect(
    rows: list[dict[str, Any]],
    refs: dict[str, dict[str, Any]],
    rounds: int,
    cells: tuple[tuple[str, str, int], ...],
    cand_exe: Path | str | None = None,
) -> tuple[
    dict[tuple[str, str, int, int, str], dict[str, Any]],
    dict[tuple[str, str, int, int], list[str]],
]:
    """Validate every timed row; return {(arm_mode, corpus, k, round, side): row} and order."""
    expected = set(cells)
    by_key: dict[tuple[str, str, int, int, str], dict[str, Any]] = {}
    order: dict[tuple[str, str, int, int], list[str]] = {}
    for row in rows:
        arm_mode = _row_arm_mode(row)
        corpus = str(row.get("corpus") or Path(str(row.get("file", ""))).stem)
        k, r = int(row["threads"]), int(row["round"])
        side = canonical_arm(str(row["arm"]), cand_exe=cand_exe)
        key = (arm_mode, corpus, k, r, side)
        if (arm_mode, corpus, k) not in expected or not 0 <= r < rounds or key in by_key:
            raise InvalidRun(f"unexpected or duplicate sample {key}")
        ref = refs.get(corpus)
        if ref is None or row.get("err") not in (None, ""):
            raise InvalidRun(f"decoder error or missing reference on {key}")
        if row.get("out") != ref["out"] or ("hash" in ref and row.get("hash") != ref["hash"]):
            raise InvalidRun(f"output mismatch on {key}")
        for field in ("wall", "cpu", "rss_kb"):
            v = row.get(field)
            if not (isinstance(v, (int, float)) and math.isfinite(v) and v > 0):
                raise InvalidRun(f"invalid {field} on {key}")
        by_key[key] = row
        order.setdefault((arm_mode, corpus, k, r), []).append(side)
    if len(by_key) != len(cells) * rounds * 2:
        raise InvalidRun(f"incomplete grid: {len(by_key)} of {len(cells) * rounds * 2} samples")
    return by_key, order


def base_station_gap_ms(rows: list[dict[str, Any]]) -> float | None:
    """Median over the base arm's rounds of `W/k - S` (bench/station_ledger.py's station gap).

    Positive means worker-bound. None when any round lacks a scanner or worker thread record,
    which the decision treats as worker-bound (the stricter wall bar applies).
    """
    gaps: list[float] = []
    for row in rows:
        s_ms, w_ms, k, _main = parse_thread_cpu(str(row.get("thread_cpu") or ""))
        if k <= 0 or s_ms <= 0.0:
            return None
        gaps.append(w_ms / k - s_ms)
    return statistics.median(gaps) if gaps else None


def cell_stats(
    by_key: dict[tuple[str, str, int, int, str], dict[str, Any]],
    order: dict[tuple[str, str, int, int], list[str]],
    arm_mode: str,
    corpus: str,
    k: int,
    rounds: int,
) -> dict[str, Any]:
    pairs = [
        (by_key[arm_mode, corpus, k, r, "base"], by_key[arm_mode, corpus, k, r, "cand"])
        for r in range(rounds)
    ]
    bw = [float(b["wall"]) for b, _ in pairs]
    cw = [float(c["wall"]) for _, c in pairs]
    bc = [float(b["cpu"]) for b, _ in pairs]
    cc = [float(c["cpu"]) for _, c in pairs]
    br = [float(b["rss_kb"]) for b, _ in pairs]
    cr = [float(c["rss_kb"]) for _, c in pairs]

    w_ratio, w_lo, w_hi = paired_ratio_ci(cw, bw)
    c_ratio, c_lo, c_hi = paired_ratio_ci(cc, bc)
    rss_gm, rss_lo, rss_hi = paired_ratio_ci(cr, br)
    base_gap = base_station_gap_ms([b for b, _ in pairs])
    if not all(math.isfinite(x) and x > 0 for x in (w_ratio, w_lo, w_hi, c_ratio, c_lo, c_hi)):
        raise InvalidRun(f"undefined confidence interval at {arm_mode}/{corpus}/{k}")

    by_pos: dict[int, list[tuple[float, float]]] = {0: [], 1: []}
    for r, (b, c) in enumerate(zip(bw, cw, strict=True)):
        seq = order.get((arm_mode, corpus, k, r), [])
        by_pos[1 if len(seq) == 2 and seq[1] == "cand" else 0].append((b, c))
    w_med, w_blo, w_bhi = bootstrap_median_ci([c / b for b, c in zip(bw, cw, strict=True)])

    b_wt = [parse_worker_thread_cpu(b) for b, _ in pairs]
    c_wt = [parse_worker_thread_cpu(c) for _, c in pairs]
    wt_ratio: float | None = None
    if all(v is not None for v in b_wt) and all(v is not None for v in c_wt):
        wt_ratio = statistics.median(
            [c / b for b, c in zip(b_wt, c_wt, strict=True)]  # type: ignore[operator]
        )

    rows = [row for pair in pairs for row in pair]
    return {
        "arm_mode": arm_mode,
        "corpus": corpus,
        "threads": k,
        # the measured route: worker threads seen in any run of the cell (else the sequential
        # `Cells` route, which has no Open endpoint), and the CPUs the runs were given
        "worker_threads_seen": any(parse_worker_thread_cpu(row) is not None for row in rows),
        "cpus": sorted({str(row.get("cpus", "")) for row in rows}),
        "wall_ratio": w_ratio,
        "wall_ci95": [w_lo, w_hi],
        "wall_base_median": statistics.median(bw),
        "wall_cand_median": statistics.median(cw),
        "wall_paired_median": w_med,
        "wall_boot_ci95": [w_blo, w_bhi],
        "cpu_ratio": c_ratio,
        "cpu_ci95": [c_lo, c_hi],
        "cpu_base_median": statistics.median(bc),
        "cpu_cand_median": statistics.median(cc),
        "worker_thread_cpu_ratio": wt_ratio,
        "position_stratified": position_stratified_ci(by_pos),
        "rss_ratio": statistics.median([c / b for b, c in zip(br, cr, strict=True)]),
        "rss_gm_ratio": rss_gm,
        "rss_gm_ci95": [rss_lo, rss_hi],
        "rss_median_delta_kib": statistics.median([c - b for b, c in zip(br, cr, strict=True)]),
        "rss_base_floor_kib": min(br),
        "rss_cand_floor_kib": min(cr),
        "rss_base_median_kib": statistics.median(br),
        "rss_cand_median_kib": statistics.median(cr),
        "rss_delta_per_worker_kib": (statistics.median(cr) - statistics.median(br)) / k,
        "base_station_gap_ms": base_gap,
        "worker_bound": base_gap is None or base_gap > 0.0,
    }


def rss_gate(c: dict[str, Any]) -> str | None:
    """The calibrated RSS rule for one cell (registration section 4, rule 2), or None if met."""
    arm, corpus, k = c["arm_mode"], c["corpus"], int(c["threads"])
    key = f"{arm}/{corpus}/{k}"
    gm = c["rss_gm_ratio"]
    if arm == LAZY_ARM and k == 1:
        floor_bar = c["rss_base_floor_kib"] + RSS_LAZY1_FLOOR_KIB
        bad = []
        if c["rss_cand_floor_kib"] > floor_bar:
            bad.append(
                f"floor {c['rss_cand_floor_kib']:.0f} KiB > base floor + "
                f"{RSS_LAZY1_FLOOR_KIB:.0f} KiB ({floor_bar:.0f})"
            )
        if gm > RSS_LAZY1_GM_MAX:
            bad.append(f"GM {gm:.4f} > {RSS_LAZY1_GM_MAX}")
        return f"rule 2: {key} RSS " + " and ".join(bad) if bad else None
    if k == 1:
        if gm <= RSS_K1_GM_MAX or c["rss_median_delta_kib"] <= RSS_K1_DELTA_KIB:
            return None
        return (
            f"rule 2: {key} RSS GM {gm:.4f} > {RSS_K1_GM_MAX} and median delta "
            f"{c['rss_median_delta_kib']:.0f} KiB > {RSS_K1_DELTA_KIB:.0f} KiB"
        )
    bar = RSS_MULTI_GM_MAX_HIGH_VAR if corpus in HIGH_VARIANCE_GUARDS else RSS_MULTI_GM_MAX
    if gm > bar:
        return f"rule 2: {key} RSS GM {gm:.4f} > {bar}"
    return None


def open_blocks(c: dict[str, Any], census: dict[str, Any]) -> int:
    """The Open-kernel blocks a cell's measured route can reach (registration section 4, rule 3):
    zero on a verified sequential `Cells` route (no worker thread in any run), else the corpus's
    census count. A parallel cell takes the census count whatever its plan (lazy or eager), the
    stricter reading.

    C6 review correction (fail closed): only a one-thread cell can be zero. `ab` runs no thread
    sampler at one thread, and `mibz2` at one thread is `BzReader::new`, whose `Seq` holds
    `Scratch<Cells>` (src/read.rs, unchanged by the source-identity check). A cell of two or more
    threads takes the census count even when no run records a worker thread, so a missing
    `thread_cpu` record can never move it to the lenient sentinel bar."""
    if int(c["threads"]) == 1 and not c["worker_threads_seen"]:
        return 0
    entry = census.get("corpora", {}).get(c["corpus"])
    if entry is None:
        raise InvalidRun(f"no census for {c['corpus']}")
    return int(entry["open_blocks"])


def decide(cells: dict[str, dict[str, Any]], census: dict[str, Any]) -> dict[str, Any]:
    """Frozen three-rule verdict (registration section 4): PASS iff rules 1-3 all hold."""
    findings: list[str] = []

    def need(key: str) -> dict[str, Any] | None:
        c = cells.get(key)
        if c is None:
            findings.append(f"rule 1: missing {key}")
        return c

    # Rule 1: speed
    lazy1 = need(f"{LAZY_ARM}/wikidata/1")
    if lazy1 is not None:
        if lazy1["wall_ratio"] > LAZY1_WALL_MAX:
            findings.append(f"rule 1: lazy/1 wall {lazy1['wall_ratio']:.4f} > {LAZY1_WALL_MAX}")
        if lazy1["wall_ci95"][1] >= LAZY1_WALL_HI:
            findings.append(
                f"rule 1: lazy/1 wall CI upper {lazy1['wall_ci95'][1]:.4f} >= {LAZY1_WALL_HI}"
            )
    w6 = need(f"{DEFAULT_ARM}/wikidata/6")
    if w6 is not None:
        if w6["wall_ratio"] > WIKI6_WALL_MAX:
            findings.append(f"rule 1: mibz2/6 wall {w6['wall_ratio']:.4f} > {WIKI6_WALL_MAX}")
        if w6["wall_ci95"][1] >= WIKI6_WALL_HI:
            findings.append(
                f"rule 1: mibz2/6 wall CI upper {w6['wall_ci95'][1]:.4f} >= {WIKI6_WALL_HI}"
            )
    w8 = need(f"{DEFAULT_ARM}/wikidata/8")
    if w8 is not None:
        if w8["cpu_ratio"] > WIKI8_CPU_MAX:
            findings.append(f"rule 1: mibz2/8 cpu {w8['cpu_ratio']:.4f} > {WIKI8_CPU_MAX}")
        if w8["cpu_ci95"][1] >= WIKI8_CPU_HI:
            findings.append(
                f"rule 1: mibz2/8 cpu CI upper {w8['cpu_ci95'][1]:.4f} >= {WIKI8_CPU_HI}"
            )
        bar = WIKI8_WALL_MAX_WORKER_BOUND if w8["worker_bound"] else WIKI8_WALL_MAX
        if w8["wall_ratio"] > bar:
            findings.append(
                f"rule 1: mibz2/8 wall {w8['wall_ratio']:.4f} > {bar} "
                f"({'worker-bound' if w8['worker_bound'] else 'not worker-bound'})"
            )

    # Rule 2: calibrated RSS, every cell
    for c in cells.values():
        finding = rss_gate(c)
        if finding:
            findings.append(finding)

    # Rule 3: guards, route-scoped (every guard cell and mibz2/wikidata/1, 4, 10). A cell
    # reaching the Open kernel keeps wall GM <= 1.010; a layout sentinel (zero Open blocks on
    # its route) fails only if its wall CI lower bound exceeds 1.000 and its GM 1.020.
    for key, c in cells.items():
        if c["corpus"] in GUARD_CORPORA or (
            c["arm_mode"] == DEFAULT_ARM
            and c["corpus"] == "wikidata"
            and int(c["threads"]) in (1, 4, 10)
        ):
            c["open_blocks"] = open_blocks(c, census)
            if c["open_blocks"] > 0:
                if c["wall_ratio"] > GUARD_WALL_MAX:
                    findings.append(
                        f"rule 3: {key} wall {c['wall_ratio']:.4f} > {GUARD_WALL_MAX} "
                        f"({c['open_blocks']} Open blocks)"
                    )
            elif (
                c["wall_ci95"][0] > SENTINEL_WALL_LO_MAX and c["wall_ratio"] > SENTINEL_WALL_GM_MAX
            ):
                findings.append(
                    f"rule 3: sentinel {key} wall {c['wall_ratio']:.4f} > {SENTINEL_WALL_GM_MAX} "
                    f"with CI lower {c['wall_ci95'][0]:.4f} > {SENTINEL_WALL_LO_MAX}"
                )

    verdict = "STOP" if findings else "PASS"
    reason = "; ".join(findings) if findings else "all frozen C6 rules hold"
    return {"verdict": verdict, "reason": reason, "findings": findings}


def mark_unregistered(summary: dict[str, Any], registered: bool) -> dict[str, Any]:
    """A smoke, non-i9 or overridden run never carries a live verdict: VOID, diagnostic only."""
    if registered or summary["verdict"] == "VOID":
        return summary
    return {
        **summary,
        "verdict": "VOID",
        "reason": "not the registered run (smoke, non-i9 host or overridden parameters); "
        "diagnostic only: " + summary["reason"],
    }


def score(
    rows: list[dict[str, Any]],
    refs: dict[str, dict[str, Any]],
    rounds: int = ROUNDS,
    cells: tuple[tuple[str, str, int], ...] = CELLS,
    cand_exe: Path | str | None = None,
    *,
    census: dict[str, Any] | None = None,
    distinct_binaries: bool = True,
    host_ok: bool = True,
) -> dict[str, Any]:
    if not host_ok:
        return {
            "verdict": "VOID",
            "reason": "host or quota check failed",
            "findings": [],
            "cells": {},
        }
    if not distinct_binaries:
        return {
            "verdict": "VOID",
            "reason": "base and candidate binaries are not distinct",
            "findings": [],
            "cells": {},
        }
    try:
        by_key, order = collect(rows, refs, rounds, cells, cand_exe)
        stats = {
            f"{arm_mode}/{corpus}/{k}": cell_stats(by_key, order, arm_mode, corpus, k, rounds)
            for arm_mode, corpus, k in cells
        }
        if census is None:
            raise InvalidRun("no Open-block census")
        verdict = decide(stats, census)
    except InvalidRun as exc:
        return {"verdict": "VOID", "reason": str(exc), "findings": [str(exc)], "cells": {}}
    return {**verdict, "cells": stats}


def format_summary(summary: dict[str, Any]) -> str:
    lines = [f"{summary['verdict']}: {summary.get('reason', '')}"]
    for name, c in summary.get("cells", {}).items():
        wlo, whi = c["wall_ci95"]
        clo, chi = c["cpu_ci95"]
        lines.append(
            f"{name:<28s} wall {c['wall_ratio']:.4f} [{wlo:.4f}, {whi:.4f}] "
            f"cpu {c['cpu_ratio']:.4f} [{clo:.4f}, {chi:.4f}] rss GM {c['rss_gm_ratio']:.4f} "
            f"d {c['rss_median_delta_kib']:+.0f} KiB"
            + (f" open {c['open_blocks']}" if "open_blocks" in c else "")
        )
    return "\n".join(lines) + "\n"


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
) -> dict[str, Any]:
    out = Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    check_baseline_env_strict()
    toolchain = output("rustc", "-Vv")
    strict_i9 = (
        not smoke
        and not allow_any_host
        and rounds is None
        and settle_s is None
        and prespin_ms is None
        and prebuilt_base is None
        and prebuilt_cand is None
    )
    if strict_i9 and not toolchain.startswith("rustc 1.99.1 "):
        raise InvalidRun("registered toolchain requires Rust 1.99.1")
    (out / "toolchain.txt").write_text(toolchain + "\n", encoding="utf-8")
    shutil.copyfile(REGISTRATION, out / "registration.md")
    source = check_source()
    host = check_host_i9(out, require_i9=strict_i9)

    eff_rounds = (2 if smoke else ROUNDS) if rounds is None else rounds
    eff_settle = ("0" if smoke else SETTLE_S) if settle_s is None else settle_s
    eff_prespin = (0 if smoke else PRESPIN_MS) if prespin_ms is None else prespin_ms
    lazy_w_counts = (1,) if smoke else LAZY_WIKIDATA_COUNTS
    def_w_counts = (1, 2) if smoke else DEFAULT_WIKIDATA_COUNTS
    g_counts = (1,) if smoke else GUARD_COUNTS
    guards = ("text", "runs") if smoke else GUARD_CORPORA
    cells: tuple[tuple[str, str, int], ...] = (
        tuple((LAZY_ARM, "wikidata", k) for k in lazy_w_counts)
        + tuple((DEFAULT_ARM, "wikidata", k) for k in def_w_counts)
        + tuple((DEFAULT_ARM, n, k) for n in guards for k in g_counts)
    )
    save_strict(
        out / "provenance.json",
        {
            **source,
            "strict_i9": strict_i9,
            "smoke": smoke,
            "allow_any_host": allow_any_host,
            "rounds": eff_rounds,
            "settle_s": eff_settle,
            "prespin_ms": eff_prespin,
            "features": FEATURES,
            "lazy_wikidata_counts": list(lazy_w_counts),
            "default_wikidata_counts": list(def_w_counts),
            "guard_corpora": list(guards),
            "guard_counts": list(g_counts),
        },
    )

    with tempfile.TemporaryDirectory(prefix="a6b-aos6-perch-", dir=out.parent) as td:
        tmp = Path(td)
        base_root = tmp / "base"
        base_wt_created = False
        if prebuilt_base is None:
            subprocess.run(
                ["git", "worktree", "add", "-q", "--detach", str(base_root), BASE],
                cwd=ROOT,
                check=True,
            )
            base_wt_created = True
        try:
            clean = {
                k: v
                for k, v in os.environ.items()
                if not k.endswith("RUSTFLAGS") and not k.startswith("CARGO_PROFILE_RELEASE_")
            }
            if prebuilt_cand is not None:
                cand_ab = Path(prebuilt_cand).resolve()
            else:
                cand_target = tmp / "target-cand"
                cmd = ["cargo", "build", "--release", "--locked", "--example", "ab"]
                if FEATURES:
                    cmd += ["--features", FEATURES]
                subprocess.run(
                    cmd,
                    cwd=ROOT,
                    check=True,
                    env={**clean, "CARGO_TARGET_DIR": str(cand_target)},
                )
                cand_ab = tmp / "cand-ab"
                shutil.copy2(cand_target / "release/examples/ab", cand_ab)

            if prebuilt_base is not None:
                bins = {"base_ab": Path(prebuilt_base).resolve(), "cand_ab": cand_ab}
            else:
                bins, _ = build_arms(
                    out,
                    tmp,
                    root=base_root,
                    base_features=FEATURES,
                    cand_features=FEATURES,
                    prebuilt_cand=cand_ab,
                )

            bin_meta, _identity = check_identity(out, bins)
            files, refs = prepare_inputs(
                out, tmp, bins, root=ROOT, smoke=smoke, guard_corpora=guards
            )
            verify_parity(out, bins, files, refs, cells=cells)
            census = run_census(out, base_root if base_wt_created else ROOT, tmp, files)

            facts = output(str(bins["base_ab"]), "env", "--facts")
            (out / "env-facts.json").write_text(facts + "\n", encoding="utf-8")
            if strict_i9:
                check_no_quota(json.loads(facts))

            common = dict(
                rounds=eff_rounds,
                pin_cpu=int(host["pin_cpu"]),
                prespin_ms=eff_prespin,
                settle_s=eff_settle,
                max_busy=MAX_BUSY if strict_i9 else "100",
                machine_state=strict_i9,
            )

            all_rows: list[dict[str, Any]] = []
            lazy_rows = run_ab_group(
                bins["base_ab"],
                bins["cand_ab"],
                out / "wikidata-lazy.jsonl",
                arm_name=LAZY_ARM,
                counts=lazy_w_counts,
                corpus_paths=[files["wikidata"]],
                **common,
            )
            for r in lazy_rows:
                r["arm_mode"] = LAZY_ARM
            all_rows.extend(lazy_rows)

            def_rows = run_ab_group(
                bins["base_ab"],
                bins["cand_ab"],
                out / "wikidata-default.jsonl",
                arm_name=DEFAULT_ARM,
                counts=def_w_counts,
                corpus_paths=[files["wikidata"]],
                **common,
            )
            for r in def_rows:
                r["arm_mode"] = DEFAULT_ARM
            all_rows.extend(def_rows)

            guard_rows = run_ab_group(
                bins["base_ab"],
                bins["cand_ab"],
                out / "guards.jsonl",
                arm_name=DEFAULT_ARM,
                counts=g_counts,
                corpus_paths=[files[n] for n in guards],
                **common,
            )
            for r in guard_rows:
                r["arm_mode"] = DEFAULT_ARM
            all_rows.extend(guard_rows)

            with (out / "runs.jsonl").open("w", encoding="utf-8") as fh:
                for row in all_rows:
                    fh.write(json.dumps(_sanitize_json(row), allow_nan=False) + "\n")

            summary = score(
                all_rows,
                refs,
                rounds=eff_rounds,
                cells=cells,
                cand_exe=bins["cand_ab"],
                census=census,
                distinct_binaries=bin_meta["distinct_binaries"],
                host_ok=True,
            )
            summary = mark_unregistered(summary, strict_i9)
        finally:
            if base_wt_created:
                subprocess.run(
                    ["git", "worktree", "remove", "--force", str(base_root)],
                    cwd=ROOT,
                    check=False,
                )

    save_strict(out / "summary.json", summary)
    txt = format_summary(summary)
    (out / "summary.txt").write_text(txt, encoding="utf-8")
    (out / "outcome.txt").write_text(
        f"{summary['verdict']}: {summary['reason']}\n", encoding="utf-8"
    )
    print(txt, end="")
    return summary


def score_dir(out: Path) -> dict[str, Any]:
    """Re-score an archived run directory cleanly from its JSONL/JSON artifacts."""
    out = Path(out).resolve()
    prov = json.loads((out / "provenance.json").read_text(encoding="utf-8"))
    bins = json.loads((out / "binaries.json").read_text(encoding="utf-8"))
    refs = json.loads((out / "inputs.json").read_text(encoding="utf-8"))

    parity_path = out / "parity.jsonl"
    parity_err: str | None = None
    if not parity_path.exists():
        parity_err = "missing parity.jsonl: timed hashes cannot be tied to libbzip2 parity"
    else:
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
    census_path = out / "census.json"
    census = json.loads(census_path.read_text(encoding="utf-8")) if census_path.exists() else None
    lazy_w_counts = tuple(prov.get("lazy_wikidata_counts", LAZY_WIKIDATA_COUNTS))
    def_w_counts = tuple(prov.get("default_wikidata_counts", DEFAULT_WIKIDATA_COUNTS))
    guards = tuple(prov.get("guard_corpora", GUARD_CORPORA))
    g_counts = tuple(prov.get("guard_counts", GUARD_COUNTS))
    cells: tuple[tuple[str, str, int], ...] = (
        tuple((LAZY_ARM, "wikidata", k) for k in lazy_w_counts)
        + tuple((DEFAULT_ARM, "wikidata", k) for k in def_w_counts)
        + tuple((DEFAULT_ARM, n, k) for n in guards for k in g_counts)
    )

    registered = (
        prov.get("strict_i9") is True
        and not prov.get("smoke")
        and prov.get("base") == BASE
        and int(prov["rounds"]) == ROUNDS
        and str(prov["settle_s"]) == SETTLE_S
        and int(prov["prespin_ms"]) == PRESPIN_MS
        and prov.get("features", FEATURES) == FEATURES
        and lazy_w_counts == LAZY_WIKIDATA_COUNTS
        and def_w_counts == DEFAULT_WIKIDATA_COUNTS
        and guards == GUARD_CORPORA
        and g_counts == GUARD_COUNTS
    )

    host_ok = True
    quota_err: str | None = None
    id_err: str | None = None
    if registered:
        facts_path = out / "env-facts.json"
        if not facts_path.exists():
            host_ok = False
            quota_err = "missing env-facts.json in registered run directory"
        else:
            try:
                check_no_quota(json.loads(facts_path.read_text(encoding="utf-8")))
            except (InvalidRun, json.JSONDecodeError) as exc:
                host_ok = False
                quota_err = str(exc)
        if census is not None and census.get("base") != BASE:
            id_err = f"census.json was built at {census.get('base')}, not BASE"
        id_path = out / "identity.json"
        if not id_path.exists():
            id_err = id_err or "missing identity.json in registered run directory"
        else:
            id_err = id_err or validate_identity_record(
                json.loads(id_path.read_text(encoding="utf-8"))
            )

    summary = score(
        rows,
        refs,
        rounds=int(prov["rounds"]),
        cells=cells,
        cand_exe=bins["cand"]["path"],
        census=census,
        distinct_binaries=bool(bins.get("distinct_binaries", False)),
        host_ok=host_ok,
    )
    if registered and parity_err is None:
        unhashed = sorted(c for c in refs if not refs[c].get("hash"))
        if unhashed:
            parity_err = f"parity.jsonl has no 64-bit hash for {', '.join(unhashed)}"

    if not host_ok and quota_err:
        summary = {**summary, "verdict": "VOID", "reason": quota_err}
    elif registered and id_err:
        summary = {**summary, "verdict": "VOID", "reason": id_err}
    elif registered and parity_err:
        summary = {**summary, "verdict": "VOID", "reason": parity_err}
    else:
        summary = mark_unregistered(summary, registered)

    save_strict(out / "summary.json", summary)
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
    p_run = sub.add_parser("run")
    p_run.add_argument("out", type=Path)
    p_run.add_argument("--smoke", action="store_true", help="Compact local smoke run (VOID)")
    p_run.add_argument("--allow-any-host", action="store_true", help="Non-i9 diagnostic run (VOID)")
    p_run.add_argument("--rounds", type=int, default=None, help="Override paired rounds (VOID)")
    p_run.add_argument("--settle", type=str, default=None, help="Override settle seconds (VOID)")
    p_run.add_argument("--prespin-ms", type=int, default=None, help="Override prespin ms (VOID)")
    p_run.add_argument("--base-ab", type=Path, default=None, help="Pre-built base ab binary (VOID)")
    p_run.add_argument("--cand-ab", type=Path, default=None, help="Pre-built cand ab binary (VOID)")
    p_score = sub.add_parser("score")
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
            )
            return 1 if res["verdict"] == "VOID" else 0
        res = score_dir(args.out)
        return 1 if res["verdict"] == "VOID" else 0
    except InvalidRun as err:
        print(f"VOID: {err}", file=sys.stderr)
        if getattr(args, "out", None):
            out = Path(args.out)
            out.mkdir(parents=True, exist_ok=True)
            (out / "outcome.txt").write_text(f"VOID: {err}\n", encoding="utf-8")
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
