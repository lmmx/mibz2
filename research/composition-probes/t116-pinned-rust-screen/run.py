#!/usr/bin/env python3
"""Reproduce the fixed T116 stage-2 arms in disposable snapshots."""

import hashlib, io, json, os, pathlib, subprocess, sys, tarfile

ROOT = pathlib.Path(__file__).resolve().parents[3]
HERE = pathlib.Path(__file__).resolve().parent
BASE = "5e7ef854e5ee867ba528fe1b2de62c2e80cdb54b"
ENV = {
    **os.environ,
    "CARGO_HOME": "/workspace/.mibz2-tools/cargo",
    "RUSTUP_HOME": "/workspace/.mibz2-tools/rustup",
    "RUSTUP_TOOLCHAIN": "1.99.1",
    "CARGO_BUILD_JOBS": "2",
}
ENV["PATH"] = ENV["CARGO_HOME"] + "/bin:" + ENV["PATH"]
ENV.pop("RUSTFLAGS", None)
ENV.pop("CARGO_TARGET_DIR", None)
VG = ROOT / "target/t116-tools/valgrind/usr/bin/valgrind"
ENV["VALGRIND_LIB"] = str(VG.parents[1] / "libexec/valgrind")
WINDOWS = sorted((ROOT / "windows/wikidata-20261019").glob("w*.bin"))


def run(cmd, log, env=ENV):
    """Execute and preserve command plus combined output."""
    with (HERE / "results" / log).open("w") as f:
        f.write("COMMAND " + repr(list(map(str, cmd))) + "\n")
        f.flush()
        subprocess.run(
            list(map(str, cmd)), cwd=ROOT, env=env, stdout=f, stderr=subprocess.STDOUT, check=True
        )


def exe(arm, kind="tie_driver"):
    """Locate an arm executable."""
    return ROOT / f"target/t116-screen/{arm}/target/release/examples/{kind}"


def build(arm):
    """Create a fresh pinned source snapshot and check parity."""
    dest = ROOT / f"target/t116-screen/{arm}"
    dest.mkdir(parents=True, exist_ok=False)
    data = subprocess.check_output(
        [
            "git",
            "archive",
            BASE,
            "Cargo.toml",
            "Cargo.lock",
            "src",
            "examples",
            "tests",
            "benches",
            "README.md",
        ],
        cwd=ROOT,
    )
    tarfile.open(fileobj=io.BytesIO(data)).extractall(dest, filter="data")
    if arm != "k4":
        patch = (
            ROOT
            / f"docs/journal/2026-12-08-routing-and-spelling/open_walk_skip/rust_lanes/{arm}_macro.patch"
        )
        subprocess.run(["patch", "-p1", "-i", str(patch)], cwd=dest, check=True)
    (dest / "examples/tie_driver.rs").write_bytes(
        (
            ROOT / "docs/journal/2026-12-08-routing-and-spelling/endpoint_tie_replace/tie_driver.rs"
        ).read_bytes()
    )
    (dest / "examples/t116_verify.rs").write_bytes(
        (
            ROOT
            / "research/permutation-constructor-probes/endpoint-packed-tie/endpoint_direct_tie.rs"
        ).read_bytes()
    )
    run(
        [
            "cargo",
            "build",
            "--locked",
            "--release",
            "--manifest-path",
            dest / "Cargo.toml",
            "--example",
            "tie_driver",
            "--example",
            "t116_verify",
        ],
        arm + "-build.log",
    )
    run([exe(arm, "t116_verify"), 1, *WINDOWS], arm + "-verify.log", {**ENV, "VERIFY_PLAIN": "1"})
    run(["objdump", "-Cd", exe(arm)], arm + ".asm")


def profile(arm, scope, smoke=False):
    """Measure the unchanged driver at the registered collection boundary."""
    label = arm + "-" + scope + ("-smoke" if smoke else "")
    cmd = [
        VG,
        "--tool=callgrind",
        "--cache-sim=yes",
        "--D1=32768,8,64",
        "--LL=262144,4,64",
        "--dump-instr=yes",
        "--read-inline-info=yes",
        f"--callgrind-out-file={HERE}/results/{label}.callgrind",
    ]
    if scope == "walk":
        cmd += ["--collect-atstart=no", "--toggle-collect=*Walk*run*"]
    run([*cmd, exe(arm), 1, *(WINDOWS[:1] if smoke else WINDOWS)], label + ".log")


if __name__ == "__main__":
    if sys.argv[1] == "build":
        build(sys.argv[2])
    elif sys.argv[1] == "profile":
        profile(sys.argv[2], sys.argv[3], len(sys.argv) > 4)
