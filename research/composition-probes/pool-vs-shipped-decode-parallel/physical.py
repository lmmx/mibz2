#!/usr/bin/env python3
"""Frozen physical i9 comparison of the whole-block pool against the shipped decode_parallel,
under one contract (decoder-composition--pool-vs-shipped-decode-parallel).

Registration: research/composition-probes/pool-vs-shipped-decode-parallel/README.md (frozen before
data). Recipe: `bench-pool-vs-shipped-i9` (physical.sh). The child runner, helpers and
memory-controller accounting are the compact flat port's comparison's
(research/composition-probes/compact-flat-production-port, itself the fully paid pool comparison's),
with the arms, corpora and decision rule of this registration. Research only: no production
default, adoption or release gate changes.

    python3 physical.py run OUT_DIR [--smoke]
    python3 physical.py score OUT_DIR [--smoke]
"""

from __future__ import annotations

import argparse
import json
import math
import os
import random
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))

import ideal_screen as base  # noqa: E402
from mtf_fold import paired_ratio_ci, t_crit_95  # noqa: E402

RECIPE = "bench-pool-vs-shipped-i9"
REGISTRATION = HERE / "README.md"
SHIPPED_SHA = "a62c6de6e99e3748105c1bbcc36e8893ea5d5ee0"  # v0.5.24 (tag py-0.5.24)
SHIPPED_BUILD = "0.5.24"
PIN_BUILD = "pin"
WIKIDATA = "wikidata-x4"
WIKIDATA_X1 = "wikidata-x1"
# wikidata x1 is the first quarter of x4 (x4 is four copies of bench/wikidata.json's corpus)
X1_BYTES = 11_854_933
X1_SHA256 = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
X1_DECODED_BYTES = 209_700_196
# guard corpora (off Wikidata), each a path under the root and its SHA-256
GUARDS = {
    "text": (
        "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
        "ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed",
    ),
    "runs": (
        "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
        "24141e111ba46d81122e4186124595690944c27ee40f31cc7c4aca52efd451ec",
    ),
    "records": (
        "research/pooled-division/corpora/records.bz2",
        "616e54bd727b056d7ff6fedb2a13c9eb411f2c512cca52ac4a419c131b135c2b",
    ),
}
# arm: (binary, child arm, build, corpus, requested threads). `PV` is the whole-block pool
# (decode_pooled, threads - 1 workers), `DP` the shipped decode_parallel, `R` the stream decoder
# read through Read; DP and PV share one contract (&[u8] in, one Vec<u8> out, folded, dropped).
ARM_SPEC = {
    "PV10": ("real-pin", "PV", PIN_BUILD, WIKIDATA, 10),
    "DP10": ("real-pin", "DP", PIN_BUILD, WIKIDATA, 10),
    "PV4": ("real-pin", "PV", PIN_BUILD, WIKIDATA, 4),
    "DP4": ("real-pin", "DP", PIN_BUILD, WIKIDATA, 4),
    "PV20": ("real-pin", "PV", PIN_BUILD, WIKIDATA, 20),
    "DP20": ("real-pin", "DP", PIN_BUILD, WIKIDATA, 20),
    "SDP10": ("real-shipped", "DP", SHIPPED_BUILD, WIKIDATA, 10),
    "R10": ("real-pin", "R", PIN_BUILD, WIKIDATA, 10),
    "PV10-x1": ("real-pin", "PV", PIN_BUILD, WIKIDATA_X1, 10),
    "DP10-x1": ("real-pin", "DP", PIN_BUILD, WIKIDATA_X1, 10),
    "PV4-x1": ("real-pin", "PV", PIN_BUILD, WIKIDATA_X1, 4),
    "DP4-x1": ("real-pin", "DP", PIN_BUILD, WIKIDATA_X1, 4),
    "PV10-text": ("real-pin", "PV", PIN_BUILD, "text", 10),
    "DP10-text": ("real-pin", "DP", PIN_BUILD, "text", 10),
    "PV10-runs": ("real-pin", "PV", PIN_BUILD, "runs", 10),
    "DP10-runs": ("real-pin", "DP", PIN_BUILD, "runs", 10),
    "PV10-records": ("real-pin", "PV", PIN_BUILD, "records", 10),
    "DP10-records": ("real-pin", "DP", PIN_BUILD, "records", 10),
}
ARMS = tuple(ARM_SPEC)
CONTROL = "DP10"  # the temperature check's reference
# (candidate, control) pairs: the primary, thread scaling on x4, input size, and the guards
PRIMARY = ("PV10", "DP10")
SCALING = (("PV4", "DP4"), ("PV20", "DP20"))
SIZE = (("PV10-x1", "DP10-x1"), ("PV4-x1", "DP4-x1"))
GUARD_PAIRS = tuple((f"PV10-{g}", f"DP10-{g}") for g in GUARDS)
REPORTED = (("PV10", "SDP10"), ("DP10", "SDP10"), ("DP10", "R10"))
WIKI_CORPORA = (WIKIDATA, WIKIDATA_X1)

CLOCK_EVENTS = ("cycles", "ref-cycles")
TSC_GHZ = 3.7  # the i9-10900K's nominal (reference-cycle) rate
IMC_EVENTS = ("uncore_imc/data_reads/", "uncore_imc/data_writes/")
# perf scales the memory controller's counts; a bare count is 64-byte lines (bench/imc.py)
SCALE = {"B": 1, "KiB": 2**10, "MiB": 2**20, "GiB": 2**30, "": 64}
IDLE_S = 0.25

ROUNDS = 12
SEED = 20261213
TIMEOUT_S = 180.0
SMOKE_THREADS = 8  # (as pool8: below this the smoke corpus engages no Open block)
SMOKE_ROUNDS = 2

DECODED_BYTES = 838_800_784
TEMP_VOID_C = 5.0
MEASUREMENT_CAP_S = 2400.0  # 18 arms x 12 rounds; about 11 minutes expected
# the frozen rule's limits (README.md, Frozen decision rule; PERFORMANCE-POLICY.md section 2)
PRIMARY_GUARDS = ("text",)  # the policy's primary class; runs and records are secondary
SECONDARY_ADVANCE = 1.05  # point estimate, wall (rule 3)
SECONDARY_STOP = 1.10  # point estimate, wall (rule 3: beyond this needs the owner)
RSS_LINE = 1.10  # rule 4's trigger, timed peak resident set (medians)
RSS_TRADE_GAIN = 0.05  # rule 4 by rule: a wall gain of at least 5% beyond noise
RSS_TRADE_MB = 64.0  # rule 4 by rule: at most 64 MB more peak resident set
# memory-controller bytes are reported, never gated here (README.md, Frozen decision rule)


class InvalidRun(RuntimeError):
    """A frozen precondition failed: nothing is measured or scored."""

    pass


def package_temp_c() -> float | None:
    """The hottest coretemp package sensor in degrees C, or None if unreadable."""
    best = None
    for hw in Path("/sys/class/hwmon").glob("hwmon*"):
        try:
            if (hw / "name").read_text().strip() != "coretemp":
                continue
        except OSError:
            continue
        for label in hw.glob("temp*_label"):
            try:
                if not label.read_text().startswith("Package"):
                    continue
                v = int((hw / label.name.replace("_label", "_input")).read_text()) / 1000
            except (OSError, ValueError):
                continue
            best = v if best is None else max(best, v)
    return best


def child(cmd: list[str], timeout: float) -> dict[str, Any]:
    """One fresh child process with per-child rusage (as research/ideal-screen/runner.py)."""
    with tempfile.TemporaryFile() as out_f, tempfile.TemporaryFile() as err_f:
        proc = subprocess.Popen(cmd, stdout=out_f, stderr=err_f, start_new_session=True)
        timed_out = False

        def kill() -> None:
            nonlocal timed_out
            timed_out = True
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except OSError:
                pass

        timer = threading.Timer(timeout, kill)
        timer.start()
        try:
            _pid, status, ru = os.wait4(proc.pid, 0)
        finally:
            timer.cancel()
        out_f.seek(0)
        err_f.seek(0)
        return {
            "rc": os.waitstatus_to_exitcode(status),
            "timed_out": timed_out,
            "stdout": out_f.read().decode("utf-8", "replace"),
            "stderr": err_f.read().decode("utf-8", "replace")[-4000:],
            "user_s": ru.ru_utime,
            "sys_s": ru.ru_stime,
            "maxrss_kib": ru.ru_maxrss,
        }


def parse_imc(text: str) -> dict[str, Any] | None:
    """Bytes and enabled share per IMC event from `perf stat -x,` output, or None."""
    got: dict[str, Any] = {}
    for line in text.splitlines():
        parts = [p.strip() for p in line.split(",")]
        if len(parts) < 3 or line.startswith("#"):
            continue
        name = parts[2]
        if name not in IMC_EVENTS:
            continue
        try:
            val = float(parts[0])
        except ValueError:
            return None
        if parts[1] not in SCALE:
            return None
        pct = None
        if len(parts) >= 5 and parts[4]:
            try:
                pct = float(parts[4])
            except ValueError:
                pct = None
        got[name] = {"bytes": val * SCALE[parts[1]], "unit": parts[1], "enabled_pct": pct}
    if set(got) != set(IMC_EVENTS):
        return None
    return got


def parse_clock(text: str) -> dict[str, float] | None:
    """System-wide cycles and reference cycles from `perf stat -x,` output, or None."""
    got: dict[str, float] = {}
    for line in text.splitlines():
        parts = [p.strip() for p in line.split(",")]
        if len(parts) < 3 or line.startswith("#") or parts[2] not in CLOCK_EVENTS:
            continue
        try:
            got[parts[2]] = float(parts[0])
        except ValueError:
            return None
    return got if set(got) == set(CLOCK_EVENTS) and got["ref-cycles"] > 0 else None


def clock_ghz(row: dict[str, Any]) -> float | None:
    """The effective clock over unhalted cycles in the timed decode: cycles / ref-cycles x TSC."""
    c = row.get("clock")
    return c["cycles"] / c["ref-cycles"] * TSC_GHZ if c else None


def median_or_none(v: list[float | None]) -> float | None:
    """The median of the readings present, or None if any is missing."""
    return None if not v or any(x is None for x in v) else statistics.median(v)


def imc_idle() -> dict[str, Any] | None:
    """One idle memory-controller reading over IDLE_S seconds: bytes per second, or None."""
    with tempfile.NamedTemporaryFile(suffix=".csv") as f:
        t0 = time.monotonic()
        rc = subprocess.run(
            [
                "perf",
                "stat",
                "-a",
                "-x,",
                "-o",
                f.name,
                "-e",
                ",".join(IMC_EVENTS),
                "--",
                "sleep",
                str(IDLE_S),
            ],
            capture_output=True,
        ).returncode
        dt = time.monotonic() - t0
        parsed = parse_imc(Path(f.name).read_text()) if rc == 0 else None
    if parsed is None:
        return None
    return {"seconds": dt, "rate_bps": sum(e["bytes"] for e in parsed.values()) / dt}


def imc_preflight() -> dict[str, Any]:
    """Whether system-wide IMC counting works for this user, and why not."""
    paranoid = None
    try:
        paranoid = Path("/proc/sys/kernel/perf_event_paranoid").read_text().strip()
    except OSError:
        pass
    if shutil.which("perf") is None:
        return {"ok": False, "why": "perf not installed", "paranoid": paranoid}
    idle = imc_idle()
    if idle is None:
        return {"ok": False, "why": "perf stat -a on uncore_imc failed", "paranoid": paranoid}
    return {"ok": True, "paranoid": paranoid, "idle": idle}


def decode_bytes(row: dict[str, Any]) -> float | None:
    """Idle-corrected memory-controller bytes over the timed decode, or None if not valid."""
    m, idle = row.get("imc"), row.get("imc_idle")
    if not m or not idle:
        return None
    if any(e["enabled_pct"] is not None and e["enabled_pct"] < 99.5 for e in m.values()):
        return None
    total = sum(e["bytes"] for e in m.values())
    return total - idle["rate_bps"] * row["child"]["wall"]


def paired_diff_ci(a: list[float], b: list[float]) -> tuple[float, float, float]:
    """Mean of paired differences a[i] - b[i] and its two-sided 95% t-interval."""
    d = [x - y for x, y in zip(a, b)]
    n = len(d)
    if n < 2:
        return float("nan"), float("nan"), float("nan")
    m = statistics.fmean(d)
    half = t_crit_95(n - 1) * statistics.stdev(d) / math.sqrt(n)
    return m, m - half, m + half


def clean_env() -> dict[str, str]:
    return {
        k: v
        for k, v in os.environ.items()
        if k not in (*base.BASELINE_FORBIDDEN_ENV_VARS, "CARGO_TARGET_DIR")
    }


def extract_shipped(root: Path) -> tuple[Path, dict[str, Any]]:
    """v0.5.24's tree under target/, unmodified, with this investigation's real child beside it
    (its dependency path rewritten to the extracted tree, Cargo.shipped.lock as its lock).
    """
    git = lambda *a, **k: subprocess.run(
        ["git", "-C", str(root), *a], capture_output=True, text=True, **k
    )
    if git("cat-file", "-e", f"{SHIPPED_SHA}^{{commit}}").returncode != 0:
        git("fetch", "--no-tags", "origin", "refs/tags/py-0.5.24")
        if git("cat-file", "-e", f"{SHIPPED_SHA}^{{commit}}").returncode != 0:
            raise InvalidRun(f"v0.5.24 commit {SHIPPED_SHA} is not available")
    tree = git("rev-parse", f"{SHIPPED_SHA}^{{tree}}").stdout.strip()
    where = root / "target" / "pool-vs-shipped-decode-parallel" / f"shipped-{SHIPPED_SHA[:12]}"
    if where.exists():
        shutil.rmtree(where)
    (where / "mibz2").mkdir(parents=True)
    archive = subprocess.Popen(
        ["git", "-C", str(root), "archive", SHIPPED_SHA], stdout=subprocess.PIPE
    )
    untar = subprocess.run(["tar", "-x", "-C", str(where / "mibz2")], stdin=archive.stdout)
    archive.stdout.close()
    if archive.wait() != 0 or untar.returncode != 0:
        raise InvalidRun("could not extract v0.5.24")
    child_dir = where / "child"
    shutil.copytree(HERE / "real" / "src", child_dir / "src")
    manifest = (HERE / "real" / "Cargo.toml").read_text()
    if manifest.count('path = "../../../.."') != 1:
        raise InvalidRun("real child manifest has no single root path to rewrite")
    (child_dir / "Cargo.toml").write_text(
        manifest.replace('path = "../../../.."', 'path = "../mibz2"')
    )
    shutil.copyfile(HERE / "real" / "Cargo.shipped.lock", child_dir / "Cargo.lock")
    return child_dir, {"commit": SHIPPED_SHA, "tree": tree, "path": str(where)}


def build(root: Path) -> tuple[dict[str, Path], dict[str, Any]]:
    """Build the two children (`--locked --release`): the real child on the pin's root crate
    with `pooled-division`, and on v0.5.24 with `pooled-division`.
    """
    env = clean_env()
    shipped_dir, shipped = extract_shipped(root)
    bins: dict[str, Path] = {}
    for name, manifest, target in (
        ("real-pin", HERE / "real" / "Cargo.toml", "pool-vs-shipped-real"),
        ("real-shipped", shipped_dir / "Cargo.toml", "pool-vs-shipped-real"),
    ):
        bins[name] = base._cargo_build_artifact(
            ["cargo", "build", "--manifest-path", str(manifest), "--locked", "--release"],
            target_name=target,
            target_kind="bin",
            cwd=manifest.parent,
            env=env,
        )
    info = {n: {"path": str(p), "sha256": base.sha256_file(p)} for n, p in bins.items()}
    info["shipped_source"] = shipped
    return bins, info


def schedule(rounds: int) -> list[list[str]]:
    """Every arm once per round, in a seeded random order (complete paired rounds)."""
    return [random.Random(SEED + r).sample(list(ARMS), len(ARMS)) for r in range(rounds)]


def arm_threads(arm: str, smoke: bool) -> int:
    """The arm's requested threads (in a smoke run, every arm at SMOKE_THREADS)."""
    return SMOKE_THREADS if smoke else ARM_SPEC[arm][4]


def child_cmd(bins: dict[str, Path], arm: str, corpus: Path, threads: int, sha: str) -> list[str]:
    binary, child_arm, build_name, _, _ = ARM_SPEC[arm]
    return [str(bins[binary]), str(corpus), str(threads), child_arm, sha, build_name]


def materialize_guards(root: Path) -> dict[str, Path]:
    """The guard corpora, each checked against its SHA-256."""
    got = {}
    for g, (rel, sha) in GUARDS.items():
        p = root / rel
        if not p.is_file() or base.sha256_file(p) != sha:
            raise InvalidRun(f"guard corpus {rel} missing or not {sha}")
        got[g] = p
    return got


def materialize_x1(x4: Path, tmp: Path) -> Path:
    """Wikidata x1: the first quarter of the verified x4 (one copy of the bench corpus), checked."""
    x1 = tmp / "x1" / "wikidata.bz2"
    x1.parent.mkdir(exist_ok=True)
    with x4.open("rb") as src:
        x1.write_bytes(src.read(X1_BYTES))
    if x1.stat().st_size != X1_BYTES or base.sha256_file(x1) != X1_SHA256:
        raise InvalidRun("wikidata x1 is not the bench corpus")
    return x1


def run(out: Path, *, smoke: bool, root: Path = base.ROOT) -> int:
    """Run the frozen attempt into `out` and score it."""
    out.mkdir(parents=True, exist_ok=True)
    rounds = SMOKE_ROUNDS if smoke else ROUNDS
    if not smoke:
        base.check_baseline_env()
    git = base.check_checkout(root, require_clean=not smoke, expected_fingerprint=None)
    (out / "commits.txt").write_text(
        f"head {git['head']}\nperformance_fingerprint {git['performance_fingerprint']}\nshipped {SHIPPED_SHA}\n"
    )
    host = base.check_host(out, require_i9=not smoke, require_perf=False)
    bins, bin_info = build(root)
    after = base.check_checkout(root, require_clean=not smoke, expected_fingerprint=None)
    if after["head"] != git["head"]:
        raise InvalidRun("HEAD moved during the build")
    imc = imc_preflight()
    print(f"memory-controller counters: {imc}", flush=True)
    if not smoke and not imc["ok"]:
        # the rule needs memory-controller bytes: no attempt is spent without them
        raise InvalidRun(f"memory-controller counters unavailable: {imc['why']}")
    if bin_info["real-shipped"]["sha256"] == bin_info["real-pin"]["sha256"]:
        raise InvalidRun("the pin's and v0.5.24's children are the same binary")
    with tempfile.TemporaryDirectory(prefix="mibz2-pool-vs-shipped-") as tmp_s:
        tmp = Path(tmp_s)
        wiki = (
            base.materialize_smoke_corpus(tmp)
            if smoke
            else base.materialize_wikidata_x4(tmp, root=root, verify_x4_sha=True)
        )
        corpora = {WIKIDATA: wiki}
        corpora[WIKIDATA_X1] = wiki if smoke else materialize_x1(wiki, tmp)
        corpora |= {g: wiki for g in GUARDS} if smoke else materialize_guards(root)
        refs = {c: base.reference_decompress(p) for c, p in corpora.items()}
        if not smoke and refs[WIKIDATA]["out"] != DECODED_BYTES:
            raise InvalidRun(f"wikidata x4 decodes to {refs[WIKIDATA]['out']} bytes")
        if not smoke and refs[WIKIDATA_X1]["out"] != X1_DECODED_BYTES:
            raise InvalidRun(f"wikidata x1 decodes to {refs[WIKIDATA_X1]['out']} bytes")
        provenance = {
            "recipe": RECIPE,
            "smoke": smoke,
            "git": after,
            "registration_sha256": base.sha256_file(REGISTRATION),
            "physical_py_sha256": base.sha256_file(Path(__file__)),
            "rounds": rounds,
            "seed": SEED,
            "arms": list(ARMS),
            "arm_spec": ARM_SPEC,
            "threads": {a: arm_threads(a, smoke) for a in ARMS},
            "imc": imc,
            "corpus_sha256": {c: base.sha256_file(p) for c, p in corpora.items()},
            "reference": refs,
            "binaries": bin_info,
            "host": host,
        }
        base.save_json(out / "provenance.json", provenance)
        order = schedule(rounds)
        rows = []
        t0 = time.monotonic()
        capped = False
        with (out / "raw_runs.jsonl").open("w") as raw:
            for r, arms in enumerate(order):
                if capped:
                    break
                for pos, arm in enumerate(arms):
                    if time.monotonic() - t0 > MEASUREMENT_CAP_S:
                        capped = True
                        print(f"measurement cap {MEASUREMENT_CAP_S:.0f} s reached", flush=True)
                        break
                    corpus = ARM_SPEC[arm][3]
                    cmd = child_cmd(
                        bins, arm, corpora[corpus], arm_threads(arm, smoke), refs[corpus]["sha256"]
                    )
                    idle = imc_idle() if imc["ok"] else None
                    temp = package_temp_c()
                    with tempfile.TemporaryDirectory(prefix="pool-vs-shipped-perf-") as fd:
                        perf_csv = Path(fd) / "imc.csv"
                        if imc["ok"]:
                            ctl, ack = Path(fd) / "ctl", Path(fd) / "ack"
                            os.mkfifo(ctl)
                            os.mkfifo(ack)
                            cmd = [
                                "perf",
                                "stat",
                                "-a",
                                "-D",
                                "-1",
                                f"--control=fifo:{ctl},{ack}",
                                "-x,",
                                "-o",
                                str(perf_csv),
                                "-e",
                                ",".join(IMC_EVENTS + CLOCK_EVENTS),
                                "--",
                                *cmd,
                                "--perf-ctl-fifo",
                                str(ctl),
                                "--perf-ack-fifo",
                                str(ack),
                            ]
                        res = child(cmd, TIMEOUT_S)
                        perf_text = perf_csv.read_text() if imc["ok"] and perf_csv.exists() else ""
                        imc_row = parse_imc(perf_text) if perf_text else None
                        clock_row = parse_clock(perf_text) if perf_text else None
                    row = {"round": r, "position": pos, "arm": arm, "temp_c_before": temp}
                    row |= {k: res[k] for k in ("rc", "timed_out", "user_s", "sys_s", "maxrss_kib")}
                    row["imc"] = imc_row
                    row["clock"] = clock_row
                    row["imc_idle"] = idle
                    try:
                        row["child"] = json.loads(res["stdout"].strip().splitlines()[-1])
                    except (ValueError, IndexError):
                        row["child"] = None
                        row["stderr"] = res["stderr"]
                    raw.write(json.dumps(row) + "\n")
                    raw.flush()
                    rows.append(row)
                    print(
                        f"round {r} {arm:>12}: rc {res['rc']} "
                        f"wall {row['child']['wall'] if row['child'] else 'n/a'}",
                        flush=True,
                    )
        base.save_json(
            out / "measurement.json",
            {"seconds": time.monotonic() - t0, "cap_s": MEASUREMENT_CAP_S, "capped": capped},
        )
    return score_dir(out, smoke=smoke)


def validate(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> list[str]:
    """Frozen VOID checks; an empty list is a valid attempt."""
    problems = []
    rounds = prov["rounds"]
    expected = {(r, a) for r in range(rounds) for a in ARMS}
    seen = {}
    for row in rows:
        key = (row["round"], row["arm"])
        if key in seen or key not in expected:
            problems.append(f"duplicate or unexpected row {key}")
        seen[key] = row
    if set(seen) != expected:
        problems.append(f"incomplete grid: {len(seen)} of {len(expected)} rows")
        return problems
    plans: dict[tuple[str, int], set] = {}
    blocks: dict[str, set] = {}
    for (r, a), row in sorted(seen.items()):
        c = row["child"]
        _, child_arm, build_name, corpus, _ = ARM_SPEC[a]
        threads = prov["threads"][a]
        ref = prov["reference"][corpus]
        if row["rc"] != 0 or row["timed_out"] or not c or c.get("termination") != "success":
            problems.append(f"round {r} {a}: failed child")
            continue
        if c["hash"] != ref["sha256"] or c["out"] != ref["out"]:
            problems.append(f"round {r} {a}: output differs from libbzip2")
        if not (isinstance(c["wall"], (int, float)) and math.isfinite(c["wall"]) and c["wall"] > 0):
            problems.append(f"round {r} {a}: invalid wall")
        if not isinstance(c.get("timed_hwm_kib"), int) or c["timed_hwm_kib"] <= 0:
            problems.append(f"round {r} {a}: no timed peak resident set")
        if c.get("build") != build_name:
            problems.append(f"round {r} {a}: build {c.get('build')}, expected {build_name}")
        plans.setdefault((build_name, threads), set()).add(
            (c["threads"], c["window"], c["lazy"], c["service"], c["pipelined"])
        )
        blocks.setdefault(corpus, set()).add(c["blocks"])
        if child_arm == "PV":
            want_path = f"decode_pooled({threads} threads: {max(threads - 1, 1)} workers + delivering thread)"
            # on Wikidata the pool must have run as the pool: every candidate a block, so the
            # chain cannot have handed the input to decode_parallel
            if corpus in WIKI_CORPORA and (
                c.get("candidates") != c.get("blocks") or not c.get("candidates_exact")
            ):
                problems.append(f"round {r} {a}: pool candidates are not exactly the blocks")
        elif child_arm == "DP":
            want_path = f"decode_parallel({threads} threads)"
        else:
            want_path = "stream"
        if c.get("timed_path") != want_path:
            problems.append(
                f"round {r} {a}: timed path {c.get('timed_path')}, expected {want_path}"
            )
        want_copied = c["out"] if child_arm == "R" else 0
        if c.get("copied_bytes") != want_copied:
            problems.append(
                f"round {r} {a}: reported copied {c.get('copied_bytes')} B, expected {want_copied}"
            )
    bins = prov.get("binaries", {})
    if bins.get("real-shipped", {}).get("sha256") == bins.get("real-pin", {}).get("sha256"):
        problems.append("the pin's and v0.5.24's children are the same binary")
    if not smoke and not (prov.get("imc") or {}).get("ok"):
        problems.append("memory-controller counters unavailable")
    if not smoke and any(row.get("temp_c_before") is None for row in rows):
        problems.append("package temperature unreadable: the matched-temperature check is unmet")
    for b, p in plans.items():
        if len(p) != 1:
            problems.append(f"decoder plan differs between {b} children: {sorted(p)}")
    for corpus, b in blocks.items():
        if len(b) != 1:
            problems.append(f"arms disagree on the block count of {corpus}: {sorted(b)}")
    return problems


def score_dir(out: Path, *, smoke: bool = False) -> int:
    """Score `out` and write score.json and outcome.txt."""
    prov = json.loads((out / "provenance.json").read_text())
    rows = [json.loads(line) for line in (out / "raw_runs.jsonl").read_text().splitlines() if line]
    res = score(rows, prov, smoke=smoke)
    base.save_json(out / "score.json", res)
    (out / "outcome.txt").write_text(res["outcome"] + "\n")
    print(json.dumps(res["summary"], indent=1))
    print(res["outcome"])
    return 0


def memory_ok(ratio: tuple[float, float, float], rss: float, rss_growth_mb: float) -> bool:
    """PERFORMANCE-POLICY.md rule 4 on the timed peak: within 10%, or traded by rule."""
    if rss <= RSS_LINE:
        return True
    gain = 1 - ratio[2]  # the gain the whole interval supports
    return gain >= RSS_TRADE_GAIN and (rss - 1) <= 2 * gain and rss_growth_mb <= RSS_TRADE_MB


def verdict(
    w: dict[str, tuple[float, float, float]],
    rss: float,
    rss_growth_mb: float,
) -> str:
    """The frozen decision rule (README.md): ADVANCE, STOP or UNRESOLVED, from the paired wall
    ratios `w` (keyed "candidate/control"). The primary pair's timed peak resident set (`rss`,
    `rss_growth_mb`) is weighed, not gated (owner direction 14 December 2026): it is reported in
    the outcome with `memory_ok`'s rule-4 reading, never a STOP.
    """
    del rss, rss_growth_mb  # reported by score(), weighed at C6
    key = lambda pair: f"{pair[0]}/{pair[1]}"
    primary = w[key(PRIMARY)]
    scaling = [w[key(pr)] for pr in SCALING]
    guards = {g: w[key(pr)] for g, pr in zip(GUARDS, GUARD_PAIRS)}
    secondary = [r for g, r in guards.items() if g not in PRIMARY_GUARDS]
    if (
        primary[1] > 1
        # an established loss on the primary corpus at another representative thread count
        or any(r[1] > 1 for r in scaling)
        or any(guards[g][1] > 1 for g in PRIMARY_GUARDS)
        # a secondary loss counts only past the limit and beyond noise
        or any(r[0] > SECONDARY_STOP and r[1] > 1 for r in secondary)
    ):
        return "STOP"
    advance = primary[2] < 1 and all(r[0] <= SECONDARY_ADVANCE for r in secondary)
    return "ADVANCE" if advance else "UNRESOLVED"


def size_readout(w: dict[str, tuple[float, float, float]]) -> str:
    """The frozen input-size readout (README.md), reported beside the verdict: ALL-SIZES when no
    Wikidata x1 cell shows an established pool loss, else ABOVE-X1.
    """
    return "ABOVE-X1" if any(w[f"{a}/{b}"][1] > 1 for a, b in SIZE) else "ALL-SIZES"


def score(rows: list[dict[str, Any]], prov: dict[str, Any], *, smoke: bool) -> dict[str, Any]:
    """The frozen VOID checks and decision rule over every row."""
    problems = validate(rows, prov, smoke=smoke)
    if problems:
        return {"outcome": "VOID: " + "; ".join(problems[:8]), "problems": problems, "summary": {}}
    rounds = prov["rounds"]
    by = {a: [None] * rounds for a in ARMS}
    for row in rows:
        by[row["arm"]][row["round"]] = row
    wall = {a: [by[a][r]["child"]["wall"] for r in range(rounds)] for a in ARMS}
    cpu = {a: [by[a][r]["user_s"] + by[a][r]["sys_s"] for r in range(rounds)] for a in ARMS}
    hwm = {a: [by[a][r]["child"]["timed_hwm_kib"] for r in range(rounds)] for a in ARMS}
    temps = {a: [by[a][r]["temp_c_before"] for r in range(rounds)] for a in ARMS}
    dbytes = {a: [decode_bytes(by[a][r]) for r in range(rounds)] for a in ARMS}
    bytes_ok = {a: all(v is not None for v in dbytes[a]) for a in ARMS}
    summary: dict[str, Any] = {"arms": {}, "imc": prov.get("imc")}
    for a in ARMS:
        known = [t for t in temps[a] if t is not None]
        out_bytes = by[a][0]["child"]["out"]
        med = statistics.median(wall[a])
        summary["arms"][a] = {
            "corpus": ARM_SPEC[a][3],
            "threads": prov["threads"][a],
            "median_wall_s": med,
            "gb_per_s": out_bytes / med / 1e9,
            "min_wall_s": min(wall[a]),
            "max_wall_s": max(wall[a]),
            "median_clock_ghz": median_or_none([clock_ghz(by[a][r]) for r in range(rounds)]),
            "median_decode_bytes": statistics.median(dbytes[a]) if bytes_ok[a] else None,
            "median_temp_c_before": statistics.median(known) if known else None,
            "median_process_cpu_s": statistics.median(cpu[a]),
            "median_process_maxrss_kib": statistics.median(
                by[a][r]["maxrss_kib"] for r in range(rounds)
            ),
            "median_timed_hwm_kib": statistics.median(hwm[a]),
        }
    t_ctl = summary["arms"][CONTROL]["median_temp_c_before"]
    void = [
        f"{a} median package temperature differs from {CONTROL} by more than 5 C"
        for a in ARMS
        if summary["arms"][a]["median_temp_c_before"] is not None
        and t_ctl is not None
        and abs(summary["arms"][a]["median_temp_c_before"] - t_ctl) > TEMP_VOID_C
    ]
    if void:
        return {"outcome": "VOID: " + "; ".join(void), "problems": void, "summary": summary}

    pairs = (PRIMARY, *SCALING, *SIZE, *GUARD_PAIRS, *REPORTED)
    key = lambda a, b: f"{a}/{b}"
    summary["wall_ratios"] = {key(a, b): paired_ratio_ci(wall[a], wall[b]) for a, b in pairs}
    summary["cpu_ratios"] = {key(a, b): paired_ratio_ci(cpu[a], cpu[b]) for a, b in pairs}
    summary["timed_hwm_ratios"] = {
        key(a, b): summary["arms"][a]["median_timed_hwm_kib"]
        / summary["arms"][b]["median_timed_hwm_kib"]
        for a, b in pairs
    }
    summary["wall_differences_ms"] = {
        f"{a}-{b}": tuple(x * 1e3 for x in paired_diff_ci(wall[a], wall[b])) for a, b in pairs
    }
    summary["dram_differences_gb"] = {
        f"{a}-{b}": (
            tuple(x / 1e9 for x in paired_diff_ci(dbytes[a], dbytes[b]))
            if bytes_ok[a] and bytes_ok[b]
            else None
        )
        for a, b in pairs
    }
    a, b = PRIMARY
    v = verdict(
        summary["wall_ratios"],
        summary["timed_hwm_ratios"][key(a, b)],
        (summary["arms"][a]["median_timed_hwm_kib"] - summary["arms"][b]["median_timed_hwm_kib"])
        / 1024,
    )
    size = size_readout(summary["wall_ratios"])
    summary["rss_rule4_by_rule"] = memory_ok(
        summary["wall_ratios"][key(a, b)],
        summary["timed_hwm_ratios"][key(a, b)],
        (summary["arms"][a]["median_timed_hwm_kib"] - summary["arms"][b]["median_timed_hwm_kib"])
        / 1024,
    )
    summary["verdict"] = v
    summary["size_readout"] = size
    tag = "SMOKE " if smoke else ""
    m = lambda x: summary["arms"][x]["median_wall_s"] * 1e3
    r = lambda d, k: f"{d[k][0]:.4f} [{d[k][1]:.4f}, {d[k][2]:.4f}]"
    w, c = summary["wall_ratios"], summary["cpu_ratios"]
    gb = lambda x: (summary["arms"][x]["median_decode_bytes"] or float("nan")) / 1e9
    outcome = (
        f"{tag}VALID: {v}, {size}; whole-block pool against the shipped decode_parallel "
        f"(one contract: &[u8] in, Vec<u8> out; Wikidata x4, 10 threads): "
        f"PV10/DP10 wall {r(w, 'PV10/DP10')} ({m('PV10'):.2f} against {m('DP10'):.2f} ms), "
        f"process CPU {r(c, 'PV10/DP10')}, timed peak RSS {summary['timed_hwm_ratios']['PV10/DP10']:.4f} "
        f"({(summary['arms']['PV10']['median_timed_hwm_kib'] - summary['arms']['DP10']['median_timed_hwm_kib']) / 1024:+.1f} MiB, "
        f"rule 4 by rule {'yes' if summary['rss_rule4_by_rule'] else 'no: weigh'}), "
        f"DRAM GB per decode PV10 {gb('PV10'):.3f} DP10 {gb('DP10'):.3f}; "
        f"threads 4 PV4/DP4 {r(w, 'PV4/DP4')}, threads 20 PV20/DP20 {r(w, 'PV20/DP20')}; "
        f"Wikidata x1 PV10-x1/DP10-x1 {r(w, 'PV10-x1/DP10-x1')}, PV4-x1/DP4-x1 {r(w, 'PV4-x1/DP4-x1')}; "
        f"against v0.5.24 PV10/SDP10 {r(w, 'PV10/SDP10')}, DP10/SDP10 {r(w, 'DP10/SDP10')} "
        f"({m('SDP10'):.2f} ms); guards "
        + ", ".join(f"{g} {r(w, key(*p))}" for g, p in zip(GUARDS, GUARD_PAIRS))
    )
    return {"outcome": outcome, "problems": [], "summary": summary}


def main(argv: list[str] | None = None) -> int:
    """Command line entry point."""
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("command", choices=("run", "score"))
    p.add_argument("out", type=Path)
    p.add_argument("--smoke", action="store_true")
    a = p.parse_args(argv)
    try:
        if a.command == "run":
            return run(a.out, smoke=a.smoke)
        return score_dir(a.out, smoke=a.smoke)
    except (InvalidRun, base.InvalidRun) as e:
        (a.out / "outcome.txt").write_text(f"INVALID: {e}\n")
        print(f"INVALID: {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
