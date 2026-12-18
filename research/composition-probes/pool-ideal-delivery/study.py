"""Collect the frozen pool cell, with the production and diagnostic binaries kept separate."""

from __future__ import annotations

import argparse
import bz2
import json
import shutil
import sys
import time
from contextlib import contextmanager
from pathlib import Path
from tempfile import TemporaryDirectory

import build

sys.path.insert(0, str(build.ROOT / "bench"))
sys.path.insert(0, str(build.ROOT / "research/ideal-screen"))
import ideal_screen
import runner

# Only this process uses the additional E factor. No change to the original
# streaming screen's registration, supported designs, scorer or receipt.
FACTORS = tuple("SCMERD")
DESIGN = "pool-ideal-delivery"
runner.VALID_FACTOR_SETS[FACTORS] = DESIGN
SCREEN = runner.arms_for_factors(FACTORS)
PAID = ("real-default", "paid-lend", "paid-stream", "paid-whole", "wake-read", "wake-lend")
ARMS = SCREEN + PAID
SEED = 20261215
ROUNDS = {"smoke": 1, "vm": 8, "i9": 12}
THREADS = {"smoke": 3, "vm": 3, "i9": 10}
BLOCKS = {"smoke": 4, "vm": 431, "i9": 1724}
# Compressed bytes and digest, decoded bytes and independent digest.
INPUTS = {
    "smoke": (
        63224,
        "3c0c5d60c87911758bf181537b5ee8f99e8ab4ddbeeee23a6f05b03804d4e749",
        1853616,
        "b01145c43e7030c60429aa16a6021a83b3e960f6756aef3fe7b32bedf7f432f9",
    ),
    "vm": (
        11854933,
        "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915",
        209700196,
        "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf",
    ),
    "i9": (
        ideal_screen.X4_COMPRESSED_BYTES,
        ideal_screen.X4_COMPRESSED_SHA256,
        ideal_screen.X4_DECODED_BYTES,
        "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf",
    ),
}


def corpus(cell: str, path: Path | None, tmp: Path) -> Path:
    if path is None:
        if cell == "smoke":
            path = ideal_screen.materialize_smoke_corpus(tmp)
        else:
            path = ideal_screen.materialize_wikidata_x4(tmp)
            if cell == "vm":
                single = tmp / "single.bz2"
                with path.open("rb") as source:
                    single.write_bytes(source.read(INPUTS["vm"][0]))
                path = single
    size, digest, out, expected = INPUTS[cell]
    if path.stat().st_size != size or build.sha(path) != digest:
        raise ValueError("unexpected compressed input")
    local = tmp / "input.bz2"
    shutil.copyfile(path, local)
    raw = local.with_name(expected + ".raw")
    with bz2.open(local, "rb") as source, raw.open("xb") as dest:
        shutil.copyfileobj(source, dest, 1 << 20)
    raw.chmod(0o400)
    local.chmod(0o400)
    if build.sha(local) != digest or raw.stat().st_size != out or build.sha(raw) != expected:
        raise ValueError("unexpected libbzip2 reference")
    return local


def stress(tmp: Path, out: Path, variants=("control", "wake")) -> None:
    # Shorter than the worker count and longer than every window. The same
    # reads exercise later-stream failures, partial reads and early teardown.
    small = bz2.compress(b"abc")
    parts = [bz2.compress((b"abc" + bytes([i])) * 257, 1 + (i % 9)) for i in range(48)]
    long = b"".join(parts)
    damaged = bytearray(parts[14])
    damaged[10] ^= 1  # block CRC
    fixtures = {
        "empty": b"",
        "empty-stream": bz2.compress(b""),
        "short": small,
        "many": long,
        "many-with-empty": bz2.compress(b"").join(parts),
        "trailing": long + b"!",
        "truncated": long[:-3],
        "bad-start": b"x" + long,
        "bad-end": long[:-5] + bytes([long[-5] ^ 1]) + long[-4:],
        "bad-block": b"".join(parts[:14] + [damaged] + parts[15:]),
        "dense": bz2.compress(bytes(range(256)) * 501, 1),
    }
    paths = []
    for name, data in fixtures.items():
        path = tmp / name
        path.write_bytes(data)
        paths.append(str(path))
    for name in variants:
        result = runner.run_child_wait4(
            [str(build.TARGET / name / "target/release/pool-study"), "--stress", *paths],
            env={"LC_ALL": "C"},
            timeout=120.0,
        )
        ideal_screen.save_json(out / f"stress-{name}.json", result)
        if result["rc"] or result["timed_out"]:
            raise ValueError(f"{name} failed stress: {result}")


def validate_build() -> dict:
    build.validate_inputs()
    record = json.loads((build.TARGET / "build.json").read_text())
    if record != {
        "base": build.BASE,
        "inputs": build.inputs(),
        "binaries": build.executables(),
        "dispatch": build.sha(build.TARGET / "dispatch"),
    }:
        raise ValueError("probe or binary changed since build")
    return record


@contextmanager
def budget(deadline: float | None):
    # Children run in their own sessions so the paired runner can kill the
    # complete perf/decoder process group. Always let it do that before the
    # outer setup timeout fires, including if the final child is slow.
    original = runner.run_child_wait4

    def bounded(cmd, *, env, timeout):
        if deadline is not None:
            available = deadline - time.monotonic()
            if available <= 0:
                raise TimeoutError("attempt budget expired")
            timeout = min(available, timeout)
        return original(cmd, env=env, timeout=timeout)

    runner.run_child_wait4 = bounded
    try:
        yield
    finally:
        runner.run_child_wait4 = original


def run(cell: str, path: Path | None, out: Path, deadline: float | None = None) -> None:
    if cell == "i9" and deadline is None:
        raise ValueError("use the bounded physical recipe")
    with budget(deadline):
        collect(cell, path, out)


def collect(cell: str, path: Path | None, out: Path) -> None:
    physical = cell == "i9"
    out.mkdir(parents=True, exist_ok=False)
    ideal_screen.check_baseline_env()
    ideal_screen.check_host(out, require_i9=physical, require_perf=physical)
    git = ideal_screen.check_checkout(
        require_clean=cell != "smoke", expected_fingerprint=build.PERFORMANCE
    )
    built = validate_build()
    with TemporaryDirectory(dir=build.TARGET) as temp:
        tmp = Path(temp)
        if cell == "smoke":
            stress(tmp, out)
        source = corpus(cell, path, tmp)
        plan = runner.build_plan(
            corpus=source,
            expected_sha256=INPUTS[cell][3],
            threads=THREADS[cell],
            rounds=max(ROUNDS[cell], runner.MIN_ROUNDS),
            placement="unpinned",
            settle=0.0,
            prespin_ms=0,
            seed=SEED,
            include_real_control=True,
            factors=FACTORS,
            label=cell,
            git_info=git,
        )
        plan.update(
            arms=list(ARMS),
            rounds=ROUNDS[cell],
            build=built,
            pins=build.PINS,
            perf_scope="timed-pass" if physical else None,
            timeout_s=180,
            expected_bytes=INPUTS[cell][2],
            blocks=BLOCKS[cell],
        )
        summary = runner.run_plan(
            plan,
            screen_bin=build.TARGET / "dispatch",
            real_bin=build.TARGET / "control/target/release/pool-study",
            out_dir=out,
            use_perf=physical,
            timeout=plan["timeout_s"],
            prewarm_s=0.0,
            perf_scope="timed",
        )
        ideal_screen.save_json(out / "summary.json", summary)
        if summary["failed"] or summary["total"] != len(ARMS) * ROUNDS[cell]:
            raise ValueError(f"failed or incomplete: {summary}")
        if build.sha(source.with_name(INPUTS[cell][3] + ".raw")) != INPUTS[cell][3]:
            raise ValueError("reference drift during cell")
        if build.sha(source) != INPUTS[cell][1] or validate_build() != built:
            raise ValueError("corpus or build drift during cell")
        if git != ideal_screen.check_checkout(
            require_clean=cell != "smoke", expected_fingerprint=build.PERFORMANCE
        ):
            raise ValueError("checkout drift during cell")
        (out / "collected.txt").write_text("complete\n")
        print(summary)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cell", choices=("vm", "smoke"))
    parser.add_argument("output", type=Path)
    parser.add_argument("--input", type=Path)
    parser.add_argument("--budget-seconds", type=int, help="optional shorter VM collection cap")
    args = parser.parse_args()
    deadline = None
    if args.budget_seconds is not None:
        if args.budget_seconds <= 0:
            parser.error("the cap must be positive")
        deadline = time.monotonic() + args.budget_seconds
    run(args.cell, args.input, args.output, deadline)
