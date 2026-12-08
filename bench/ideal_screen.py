#!/usr/bin/env python3
"""Frozen C1a physical i9 five-factor (S/C/M/R/D) paired ideal-parts screen driver.

Implements the workstation recipe `bench-ideal-screen` for `ideal-parts-model-renewal-run`:
1. Verifies clean checkout, baseline codegen env, performance-input fingerprint, and i9-10900K host.
2. Builds `research/ideal-screen` and `research/ideal-screen/real-control` in place (`--locked --release`).
3. Materializes `wikidata x4` strictly outside `OUT_DIR` (reusing verified local cache or fetching
   `bench-data` at `--depth 1` into a private temporary git repo), verifies compressed SHA-256
   `0b820d14...`, and independently computes decompressed size and SHA-256 via C libbzip2.
4. Executes `research/ideal-screen/runner.py` (`plan` + `run` with `--perf --perf-scope timed`,
   12 paired rounds, 17 arms, unpinned 10T, `--settle 0.0`, `--seed 20261201`, `--timeout 180`).
5. Executes `research/ideal-screen/score.py --dir OUT_DIR --require-i9 --out OUT_DIR/score.json`,
   writes `score.txt` and `outcome.txt` (`VALID`/`VOID`) before bundling so scored `VOID` runs
   archive truthfully instead of falling back to `INCOMPLETE`.

Claim: frontier/claims/ideal-parts-model-renewal-run.toml
Registration: docs/journal/2026-11-24-algorithm-level/ideal-parts/renewal-s5-registration.md

Usage:
    python3 bench/ideal_screen.py run OUT_DIR [--smoke] [--perf] [--threads N] [--rounds N]
    python3 bench/ideal_screen.py score OUT_DIR [--require-i9]
"""

from __future__ import annotations

import argparse
import bz2
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

BENCH_DIR = Path(__file__).resolve().parent
ROOT = BENCH_DIR.parent
if str(BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(BENCH_DIR))

import wikidata  # noqa: E402

REGISTRATION = (
    ROOT / "docs/journal/2026-11-24-algorithm-level/ideal-parts/renewal-s5-registration.md"
)
RUNNER_SCRIPT = ROOT / "research/ideal-screen/runner.py"
SCORE_SCRIPT = ROOT / "research/ideal-screen/score.py"
SCREEN_MANIFEST = ROOT / "research/ideal-screen/Cargo.toml"
REAL_MANIFEST = ROOT / "research/ideal-screen/real-control/Cargo.toml"

# Frozen parameters from docs/journal/2026-11-24-algorithm-level/ideal-parts/renewal-s5-registration.md
EXPECTED_PERFORMANCE_FINGERPRINT = (
    "a3608a9babf26a8bebe07d3f11048afc05b7ae1665c9303965333878dfdeac4e"
)
X4_COMPRESSED_SHA256 = "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"
X4_COMPRESSED_BYTES = 47_419_732
X4_DECODED_BYTES = 838_800_784

FACTORS = "SCMRD"
THREADS = 10
ROUNDS = 12
SMOKE_THREADS = 8
SMOKE_ROUNDS = 8
PLACEMENT = "unpinned"
SETTLE_S = 0.0
PRESPIN_MS = 0
SEED = 20261201
TIMEOUT_S = 180.0
PERF_SCOPE = "timed"

BASELINE_FORBIDDEN_ENV_VARS = (
    "RUSTFLAGS",
    "CARGO_BUILD_RUSTFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
    "CARGO_PROFILE_RELEASE_LTO",
    "CARGO_PROFILE_RELEASE_CODEGEN_UNITS",
    "CARGO_PROFILE_RELEASE_OPT_LEVEL",
)


class InvalidRun(ValueError):
    """A registered prerequisite failed before scoring could produce a valid i9 run."""


def output(*args: str, cwd: Path = ROOT, env: dict[str, str] | None = None) -> str:
    return subprocess.check_output(args, cwd=cwd, text=True, env=env).strip()


def save_json(path: Path, obj: Any) -> None:
    path.write_text(json.dumps(obj, indent=2, allow_nan=False) + "\n", encoding="utf-8")


def sha256_file(path: Path) -> str:
    with path.open("rb") as fh:
        return hashlib.file_digest(fh, "sha256").hexdigest()


def reference_decompress(path: Path) -> dict[str, Any]:
    """Independently decompress with C libbzip2 (`bz2.open`) and return exact size + SHA-256."""
    digest = hashlib.sha256()
    size = 0
    with bz2.open(path, "rb") as source:
        while chunk := source.read(1 << 20):
            size += len(chunk)
            digest.update(chunk)
    return {"out": size, "sha256": digest.hexdigest()}


def parse_lscpu_e(text: str) -> list[list[int]]:
    """Parse `lscpu -e` output into physical-core CPU lists [[cpu, sibling], ...]."""
    lines = [ln for ln in text.splitlines() if ln.strip()]
    if not lines:
        return []
    head = lines[0].split()
    if "CPU" not in head or "CORE" not in head:
        return []
    cpu_i, core_i = head.index("CPU"), head.index("CORE")
    cores: dict[int, list[int]] = {}
    for ln in lines[1:]:
        cols = ln.split()
        if len(cols) > max(cpu_i, core_i) and cols[cpu_i].isdigit() and cols[core_i].isdigit():
            cores.setdefault(int(cols[core_i]), []).append(int(cols[cpu_i]))
    return [sorted(cs) for _, cs in sorted(cores.items())]


def check_baseline_env(env: dict[str, str] | None = None) -> None:
    """Enforce default baseline x86-64 codegen with no ambient RUSTFLAGS or profile overrides."""
    cur = os.environ if env is None else env
    for var in BASELINE_FORBIDDEN_ENV_VARS:
        val = cur.get(var, "").strip()
        if val:
            raise InvalidRun(
                f"non-empty {var}={val!r}; registered screen requires baseline codegen"
            )


def _read_optional(path: Path) -> str | None:
    try:
        return path.read_text(encoding="utf-8", errors="replace").strip()
    except OSError:
        return None


def _read_cpu_quota() -> dict[str, Any]:
    """Read cgroup v2 cpu.max if visible; returns {'state': 'unlimited'|'limited'|'unknown', ...}."""
    cg = _read_optional(Path("/proc/self/cgroup"))
    if not cg:
        return {"state": "unknown", "raw": None}
    rel = None
    for line in cg.splitlines():
        if line.startswith("0::"):
            rel = line[3:].strip()
            break
    if not rel:
        return {"state": "unknown", "raw": None}
    cur = Path("/sys/fs/cgroup") / rel.lstrip("/")
    while True:
        raw = _read_optional(cur / "cpu.max")
        if raw:
            parts = raw.split()
            if parts and parts[0] != "max":
                return {"state": "limited", "raw": raw, "path": str(cur / "cpu.max")}
        if cur == Path("/sys/fs/cgroup") or cur == cur.parent:
            break
        cur = cur.parent
    return {"state": "unlimited", "raw": "max"}


def check_host(
    out: Path,
    *,
    require_i9: bool,
    require_perf: bool,
    lscpu_txt: str | None = None,
    lscpu_e_txt: str | None = None,
    allowed_cpus: set[int] | None = None,
    perf_path: str | None = None,
) -> dict[str, Any]:
    """Record host CPU/topology/kernel telemetry and enforce i9-10900K + perf when strict."""
    if lscpu_txt is None:
        lscpu_txt = output("lscpu")
    if lscpu_e_txt is None:
        lscpu_e_txt = output("lscpu", "-e")
    (out / "lscpu.txt").write_text(lscpu_txt + "\n", encoding="utf-8")
    (out / "lscpu-e.txt").write_text(lscpu_e_txt + "\n", encoding="utf-8")
    (out / "uname.txt").write_text(f"{' '.join(platform.uname())}\n", encoding="utf-8")

    cores = parse_lscpu_e(lscpu_e_txt)
    cpus = {cpu for core in cores for cpu in core}
    allowed = os.sched_getaffinity(0) if allowed_cpus is None else set(allowed_cpus)
    resolved_perf = shutil.which("perf") if perf_path is None else perf_path
    quota = _read_cpu_quota()

    info = {
        "n_cores": len(cores),
        "n_cpus": len(cpus),
        "cpus_allowed": sorted(allowed),
        "governor": _read_optional(Path("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")),
        "no_turbo": _read_optional(Path("/sys/devices/system/cpu/intel_pstate/no_turbo")),
        "aslr": _read_optional(Path("/proc/sys/kernel/randomize_va_space")),
        "perf_event_paranoid": _read_optional(Path("/proc/sys/kernel/perf_event_paranoid")),
        "perf_bin": resolved_perf,
        "cpu_quota": quota,
        "require_i9": require_i9,
    }
    save_json(out / "host.json", info)

    if require_i9:
        if "i9-10900K" not in lscpu_txt:
            raise InvalidRun("workstation model differs from registered i9-10900K")
        if len(cores) != 10 or len(cpus) != 20 or cpus != allowed:
            raise InvalidRun(
                f"expected unrestricted 10-core/20-CPU i9 topology, got "
                f"{len(cores)} cores / {len(cpus)} CPUs / allowed={sorted(allowed)}"
            )
        if quota.get("state") == "limited":
            raise InvalidRun(f"registered run requires no CPU quota; cgroup cpu.max={quota!r}")
    if require_perf and not resolved_perf:
        raise InvalidRun("perf binary not found on PATH; timed-pass perf counters are required")
    return info


def check_checkout(
    root: Path = ROOT,
    *,
    require_clean: bool = True,
    expected_fingerprint: str | None = EXPECTED_PERFORMANCE_FINGERPRINT,
) -> dict[str, Any]:
    """Verify git cleanliness, HEAD SHA, and performance-input fingerprint (shallow-safe)."""
    head = output("git", "rev-parse", "HEAD", cwd=root)
    porcelain = output("git", "status", "--porcelain", cwd=root)
    dirty = bool(porcelain)
    shallow = output("git", "rev-parse", "--is-shallow-repository", cwd=root) == "true"

    tools_dir = str(root / "frontier" / "tools")
    fp_proc = subprocess.run(
        [
            sys.executable,
            "-c",
            (
                "import sys; sys.path.insert(0, sys.argv[1]); "
                "import frontier as f; "
                "print(f.performance_input_fingerprint(sys.argv[2]).get('full_sha256') or '')"
            ),
            tools_dir,
            head,
        ],
        cwd=root,
        capture_output=True,
        text=True,
    )
    perf_fp = fp_proc.stdout.strip() if fp_proc.returncode == 0 else ""
    if len(perf_fp) != 64 or any(c not in "0123456789abcdef" for c in perf_fp):
        raise InvalidRun(
            f"unable to compute performance_input_fingerprint at {head}: {fp_proc.stderr.strip()}"
        )
    if require_clean and dirty:
        raise InvalidRun(f"checkout is not clean before screen run:\n{porcelain}")
    if expected_fingerprint is not None and perf_fp != expected_fingerprint:
        raise InvalidRun(
            f"performance_input_fingerprint {perf_fp} differs from registered "
            f"{expected_fingerprint}; re-freeze registration before running"
        )
    return {
        "head": head,
        "dirty": dirty,
        "shallow": shallow,
        "performance_fingerprint": perf_fp,
    }


def _cargo_build_artifact(
    cmd: list[str],
    *,
    target_name: str,
    target_kind: str,
    cwd: Path,
    env: dict[str, str],
) -> Path:
    """Run `cargo build --message-format=json-render-diagnostics` and return the artifact path."""
    proc = subprocess.run(
        [*cmd, "--message-format=json-render-diagnostics"],
        cwd=cwd,
        env=env,
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        raise InvalidRun(f"cargo build failed ({' '.join(cmd)}): {proc.stderr.strip()[-1500:]}")
    found: list[Path] = []
    for line in proc.stdout.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        if (
            msg.get("reason") == "compiler-artifact"
            and msg.get("executable")
            and msg.get("target", {}).get("name") == target_name
            and target_kind in msg.get("target", {}).get("kind", [])
        ):
            found.append(Path(msg["executable"]))
    if len(found) != 1 or not found[0].is_file():
        raise InvalidRun(
            f"cargo build did not produce unique {target_kind} {target_name!r}: {found}"
        )
    return found[0].resolve()


def build_screen_binaries(
    *,
    root: Path = ROOT,
    prebuilt_screen: Path | None = None,
    prebuilt_real: Path | None = None,
) -> tuple[Path, Path, dict[str, Any]]:
    """Build `ideal-screen` and `ideal-screen-real-control` in place with `--locked --release`."""
    clean_env = {
        k: v
        for k, v in os.environ.items()
        if k not in (*BASELINE_FORBIDDEN_ENV_VARS, "CARGO_TARGET_DIR")
    }
    if prebuilt_screen is not None:
        screen_bin = Path(prebuilt_screen).resolve()
    else:
        screen_bin = _cargo_build_artifact(
            [
                "cargo",
                "build",
                "--manifest-path",
                str(root / "research/ideal-screen/Cargo.toml"),
                "--locked",
                "--release",
            ],
            target_name="ideal-screen",
            target_kind="bin",
            cwd=root,
            env=clean_env,
        )
    if prebuilt_real is not None:
        real_bin = Path(prebuilt_real).resolve()
    else:
        real_bin = _cargo_build_artifact(
            [
                "cargo",
                "build",
                "--manifest-path",
                str(root / "research/ideal-screen/real-control/Cargo.toml"),
                "--locked",
                "--release",
            ],
            target_name="ideal-screen-real-control",
            target_kind="bin",
            cwd=root,
            env=clean_env,
        )
    screen_sha = sha256_file(screen_bin)
    real_sha = sha256_file(real_bin)
    if screen_sha == real_sha:
        raise InvalidRun(
            f"ideal-screen and ideal-screen-real-control share SHA-256 {screen_sha}; "
            "default-feature control must be distinct from the oracle build"
        )
    meta = {
        "ideal_screen": {"path": str(screen_bin), "sha256": screen_sha},
        "ideal_screen_real_control": {"path": str(real_bin), "sha256": real_sha},
        "distinct_binaries": True,
    }
    return screen_bin, real_bin, meta


def _build_windows_example(tmp: Path, *, root: Path = ROOT) -> Path:
    """Build `examples/windows.rs` into an isolated temporary target dir."""
    clean_env = {k: v for k, v in os.environ.items() if k not in BASELINE_FORBIDDEN_ENV_VARS}
    clean_env["CARGO_TARGET_DIR"] = str(tmp / "target-windows")
    return _cargo_build_artifact(
        ["cargo", "build", "--release", "--locked", "--example", "windows"],
        target_name="windows",
        target_kind="example",
        cwd=root,
        env=clean_env,
    )


def _find_cached_wikidata_single(root: Path, expected_sha: str) -> Path | None:
    """Check read-only local cache locations for a SHA-verified single `wikidata.bz2`."""
    candidates = [root / "corpora/wikidata.bz2"]
    xdg_cache = os.environ.get("XDG_CACHE_HOME", "")
    cache_base = Path(xdg_cache) if xdg_cache.startswith("/") else Path.home() / ".cache"
    candidates.append(cache_base / "mibz2" / "wikidata.bz2")
    for path in candidates:
        if path.is_file() and sha256_file(path) == expected_sha:
            return path
    return None


def materialize_wikidata_x4(
    tmp: Path,
    *,
    root: Path = ROOT,
    windows_exe: Path | None = None,
    verify_x4_sha: bool = True,
) -> Path:
    """Shallow-safely materialize `wikidata x4` strictly inside `tmp` (never inside `OUT_DIR`)."""
    spec = json.loads((root / "bench/wikidata.json").read_text(encoding="utf-8"))
    wiki = _find_cached_wikidata_single(root, spec["corpus_sha256"])
    if wiki is None:
        win = tmp / "windows"
        win.mkdir(exist_ok=True)
        bench_git = tmp / "bench-data-git"
        bench_git.mkdir(exist_ok=True)
        subprocess.run(["git", "init", "-q"], cwd=bench_git, check=True)
        remote_url = output("git", "remote", "get-url", "origin", cwd=root)
        subprocess.run(
            ["git", "fetch", "--depth", "1", "--no-tags", remote_url, "bench-data"],
            cwd=bench_git,
            check=True,
        )
        for w in spec["windows"]:
            name = w["name"] + ".bin"
            (win / name).write_bytes(
                subprocess.check_output(
                    ["git", "show", f"FETCH_HEAD:{spec['windows_dir']}/{name}"],
                    cwd=bench_git,
                )
            )
        win_bin = _build_windows_example(tmp, root=root) if windows_exe is None else windows_exe
        wiki = tmp / "wikidata-single.bz2"
        wikidata.build(spec, win, str(win_bin), wiki)

    x4_dir = tmp / "x4"
    x4_dir.mkdir(exist_ok=True)
    x4 = x4_dir / "wikidata.bz2"
    with x4.open("wb") as dest:
        for _ in range(4):
            with wiki.open("rb") as source:
                shutil.copyfileobj(source, dest)
    if verify_x4_sha:
        got_sha = sha256_file(x4)
        got_size = x4.stat().st_size
        if got_sha != X4_COMPRESSED_SHA256 or got_size != X4_COMPRESSED_BYTES:
            raise InvalidRun(
                f"wikidata x4 mismatch: got ({got_size} B, {got_sha}), "
                f"expected ({X4_COMPRESSED_BYTES} B, {X4_COMPRESSED_SHA256})"
            )
    return x4


def materialize_smoke_corpus(tmp: Path) -> Path:
    """Build a compact mixed-route corpus covering OpenCells four-lane and non-Open blocks."""
    labels = (
        b"alpha",
        b"beta",
        b"gamma",
        b"delta",
        b"epsilon",
        b"zeta",
        b"eta",
        b"theta",
        b"iota",
        b"kappa",
        b"lambda",
        b"mu",
    )
    state = 0x1234_5678
    chunks: list[bytes] = []
    total = 0
    i = 0
    while total < 850_000:
        state = (state * 6364136223846793005 + 1442695040888963407) & 0xFFFF_FFFF_FFFF_FFFF
        label = labels[(state >> 33) % len(labels)]
        state = (state * 6364136223846793005 + 1442695040888963407) & 0xFFFF_FFFF_FFFF_FFFF
        p31 = (state >> 33) % 4
        line = (
            b'{"id":"Q'
            + str(i // 64).encode()
            + b'","label":"'
            + label
            + b'","P31":'
            + str(p31).encode()
            + b',"lang":"en"}\n'
        )
        chunks.append(line)
        total += len(line)
        i += 1
    open_stream = b"".join(chunks)
    dense_stream = bytes(range(256)) * 600
    corpus = tmp / "smoke-mixed.bz2"
    corpus.write_bytes(
        bz2.compress(open_stream, 9) + bz2.compress(dense_stream, 1) + bz2.compress(open_stream, 9)
    )
    return corpus


def format_outcome(score_res: dict[str, Any], *, smoke: bool = False) -> str:
    """Format the single-line `outcome.txt` summary from `score.py`'s JSON result."""
    verdict = str(score_res.get("verdict") or "VOID")
    if smoke:
        return f"SMOKE ({verdict}; not the registered run)"
    if verdict == "VALID":
        eligible = "true" if score_res.get("receipt_eligible") else "false"
        oc = score_res.get("oracle_checks", "unknown")
        pc = score_res.get("paired_controls", "unknown")
        cc = score_res.get("cache_controls", "unknown")
        return f"VALID (receipt_eligible={eligible}; oracle={oc}, paired={pc}, cache={cc})"
    reasons = [str(r) for r in (score_res.get("void_reasons") or []) if str(r).strip()]
    detail = "; ".join(reasons[:3]) if reasons else "unspecified void reason"
    return f"VOID: {detail}"


def run(
    out: Path,
    *,
    root: Path = ROOT,
    smoke: bool = False,
    use_perf: bool | None = None,
    threads: int | None = None,
    rounds: int | None = None,
    prebuilt_screen: Path | None = None,
    prebuilt_real: Path | None = None,
) -> dict[str, Any]:
    """Run the frozen five-factor ideal-parts screen (or `--smoke` validation) into `out`."""
    out.mkdir(parents=True, exist_ok=True)
    require_i9 = not smoke
    eff_perf = (not smoke) if use_perf is None else use_perf
    eff_threads = (SMOKE_THREADS if smoke else THREADS) if threads is None else threads
    eff_rounds = (SMOKE_ROUNDS if smoke else ROUNDS) if rounds is None else rounds

    if not smoke:
        check_baseline_env()

    git_before = check_checkout(
        root,
        require_clean=not smoke,
        expected_fingerprint=None if smoke else EXPECTED_PERFORMANCE_FINGERPRINT,
    )
    (out / "commit.txt").write_text(f"{git_before['head']}\n", encoding="utf-8")
    (out / "commits.txt").write_text(
        f"head {git_before['head']}\n"
        f"performance_fingerprint {git_before['performance_fingerprint']}\n",
        encoding="utf-8",
    )

    host_info = check_host(out, require_i9=require_i9, require_perf=eff_perf)

    screen_bin, real_bin, bin_meta = build_screen_binaries(
        root=root,
        prebuilt_screen=prebuilt_screen,
        prebuilt_real=prebuilt_real,
    )

    # In-place cargo builds must leave the repository status clean before runner.py plan.
    git_after = check_checkout(
        root,
        require_clean=not smoke,
        expected_fingerprint=None if smoke else EXPECTED_PERFORMANCE_FINGERPRINT,
    )

    with tempfile.TemporaryDirectory(prefix="mibz2-ideal-screen-") as tmp_str:
        tmp = Path(tmp_str)
        if smoke:
            corpus = materialize_smoke_corpus(tmp)
        else:
            corpus = materialize_wikidata_x4(tmp, root=root, verify_x4_sha=True)

        # Guard: corpus must strictly live outside `out` so bench/bundle.sh never archives 47.4 MB.
        try:
            corpus.resolve().relative_to(out.resolve())
        except ValueError:
            pass
        else:
            raise InvalidRun(f"corpus {corpus} must live outside bundle directory {out}")

        corpus_sha = sha256_file(corpus)
        corpus_bytes = corpus.stat().st_size
        ref = reference_decompress(corpus)
        if not smoke and ref["out"] != X4_DECODED_BYTES:
            raise InvalidRun(
                f"wikidata x4 decoded bytes {ref['out']} != expected {X4_DECODED_BYTES}"
            )

        reg_path = (
            root / "docs/journal/2026-11-24-algorithm-level/ideal-parts/renewal-s5-registration.md"
        )
        reg_sha = sha256_file(reg_path) if reg_path.is_file() else None
        provenance = {
            "recipe": "bench-ideal-screen",
            "smoke": smoke,
            "git": git_after,
            "registration": str(reg_path.relative_to(root)),
            "registration_sha256": reg_sha,
            "factors": FACTORS,
            "requested_threads": eff_threads,
            "rounds": eff_rounds,
            "placement": PLACEMENT,
            "settle_s": SETTLE_S,
            "prespin_ms": PRESPIN_MS,
            "seed": SEED,
            "timeout_s": TIMEOUT_S,
            "use_perf": eff_perf,
            "perf_scope": PERF_SCOPE if eff_perf else None,
            "binaries": bin_meta,
            "corpus": {
                "name": corpus.name,
                "compressed_bytes": corpus_bytes,
                "compressed_sha256": corpus_sha,
                "decoded_bytes": ref["out"],
                "expected_output_sha256": ref["sha256"],
            },
            "host": host_info,
        }
        save_json(out / "provenance.json", provenance)
        (out / "inputs.txt").write_text(
            f"{bin_meta['ideal_screen']['sha256']}  ideal-screen\n"
            f"{bin_meta['ideal_screen_real_control']['sha256']}  ideal-screen-real-control\n"
            f"{corpus_sha}  {corpus.name} (compressed, {corpus_bytes} B)\n"
            f"{ref['sha256']}  {corpus.name} (decoded, {ref['out']} B)\n",
            encoding="utf-8",
        )

        runner_script = root / "research/ideal-screen/runner.py"
        score_script = root / "research/ideal-screen/score.py"
        plan_path = out / "plan.json"

        plan_cmd = [
            sys.executable,
            str(runner_script),
            "plan",
            "--corpus",
            str(corpus),
            "--expected-sha256",
            ref["sha256"],
            "--threads",
            str(eff_threads),
            "--rounds",
            str(eff_rounds),
            "--factors",
            FACTORS,
            "--placement",
            PLACEMENT,
            "--settle",
            str(SETTLE_S),
            "--prespin-ms",
            str(PRESPIN_MS),
            "--seed",
            str(SEED),
            "--out",
            str(plan_path),
        ]
        subprocess.run(plan_cmd, cwd=root, check=True)

        run_cmd = [
            sys.executable,
            str(runner_script),
            "run",
            "--plan",
            str(plan_path),
            "--bin",
            str(screen_bin),
            "--real-bin",
            str(real_bin),
            "--out",
            str(out),
            "--timeout",
            str(TIMEOUT_S),
            "--prewarm",
            "0.0",
        ]
        if eff_perf:
            run_cmd.extend(["--perf", "--perf-scope", PERF_SCOPE])
        # Do not abort on non-zero child failures: score.py records the exact VOID reasons.
        run_proc = subprocess.run(run_cmd, cwd=root)
        if run_proc.returncode != 0:
            print(
                f"bench-ideal-screen: runner.py exited {run_proc.returncode}; "
                "proceeding to score.py to record VOID reasons",
                file=sys.stderr,
            )

    score_path = out / "score.json"
    score_cmd = [
        sys.executable,
        str(score_script),
        "--dir",
        str(out),
        "--out",
        str(score_path),
    ]
    if require_i9:
        score_cmd.append("--require-i9")
    score_proc = subprocess.run(score_cmd, cwd=root, capture_output=True, text=True)
    if score_proc.stdout:
        (out / "score.txt").write_text(score_proc.stdout, encoding="utf-8")
        print(score_proc.stdout, end="")
    if score_proc.stderr:
        print(score_proc.stderr, end="", file=sys.stderr)
    if not score_path.is_file():
        raise InvalidRun(
            f"score.py exited {score_proc.returncode} without writing {score_path.name}"
        )

    score_res = json.loads(score_path.read_text(encoding="utf-8"))
    outcome = format_outcome(score_res, smoke=smoke)
    (out / "outcome.txt").write_text(outcome + "\n", encoding="utf-8")
    print(f"bench-ideal-screen: OUTCOME: {outcome}")
    return score_res


def score_dir(out: Path, *, root: Path = ROOT, require_i9: bool = True) -> tuple[int, str]:
    """Re-score an existing bundle directory via `research/ideal-screen/score.py`."""
    score_script = root / "research/ideal-screen/score.py"
    cmd = [sys.executable, str(score_script), "--dir", str(out)]
    if require_i9:
        cmd.append("--require-i9")
    proc = subprocess.run(cmd, cwd=root, capture_output=True, text=True)
    return proc.returncode, proc.stdout + proc.stderr


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="cmd", required=True)

    pr = sub.add_parser("run", help="Run the frozen five-factor ideal-parts screen")
    pr.add_argument("out", type=Path)
    pr.add_argument("--smoke", action="store_true", help="any host, synthetic mixed-route corpus")
    pr.add_argument("--perf", action="store_true", default=None, help="force timed perf counters")
    pr.add_argument("--no-perf", action="store_false", dest="perf", help="disable perf counters")
    pr.add_argument("--threads", type=int, default=None)
    pr.add_argument("--rounds", type=int, default=None)
    pr.add_argument("--prebuilt-screen", type=Path, default=None)
    pr.add_argument("--prebuilt-real", type=Path, default=None)

    ps = sub.add_parser("score", help="Score an existing ideal-screen bundle directory")
    ps.add_argument("out", type=Path)
    ps.add_argument("--no-require-i9", action="store_true")

    args = ap.parse_args(argv)
    out = args.out.resolve()

    if args.cmd == "score":
        rc, text = score_dir(out, require_i9=not args.no_require_i9)
        print(text, end="")
        return rc

    if not args.smoke and (
        args.perf is False
        or args.threads is not None
        or args.rounds is not None
        or args.prebuilt_screen is not None
        or args.prebuilt_real is not None
    ):
        out.mkdir(parents=True, exist_ok=True)
        msg = "VOID: parameter overrides are permitted only with --smoke"
        (out / "outcome.txt").write_text(msg + "\n", encoding="utf-8")
        print(msg, file=sys.stderr)
        return 1

    try:
        res = run(
            out,
            smoke=args.smoke,
            use_perf=args.perf,
            threads=args.threads,
            rounds=args.rounds,
            prebuilt_screen=args.prebuilt_screen,
            prebuilt_real=args.prebuilt_real,
        )
    except InvalidRun as err:
        out.mkdir(parents=True, exist_ok=True)
        (out / "outcome.txt").write_text(f"VOID: {err}\n", encoding="utf-8")
        print(f"VOID: {err}", file=sys.stderr)
        return 1
    return 0 if res.get("verdict") == "VALID" else 1


if __name__ == "__main__":
    raise SystemExit(main())
