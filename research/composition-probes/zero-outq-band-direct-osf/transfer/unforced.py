"""Validate a future native-dispatch build separately from the VM experiment."""

import argparse
import hashlib
import subprocess
from pathlib import Path

import build

ARMS = ["stock", "legacy", "ew", "early", "late"]
GATE = "    parallel::pool_workers_here(threads, Kernels::detect())?;"
BYPASS = "    if threads == 0 { return None; }"


def check_source(dst, arm, witness):
    src = dst / "src"
    lib = src / "lib.rs"
    text = lib.read_text()
    assert text.count(GATE) == 1 and BYPASS not in text
    assert ('eprintln!("placed' in text) == witness
    if arm == "stock" and not witness:
        original = subprocess.check_output(["git", "show", build.STOCK + ":src/lib.rs"],
                                           cwd=build.ROOT)
        assert lib.read_bytes() == original
    digest = hashlib.sha256()
    for path in sorted(src.rglob("*.rs")):
        digest.update(str(path.relative_to(dst)).encode() + b"\0")
        digest.update(hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


def prepare(arm, witness, link):
    # The VM bypass and this reversal are each exact, single replacements.
    dst = build.stage(arm, witness=witness)
    build.change(dst / "src/lib.rs", BYPASS, GATE)
    h = check_source(dst, arm, witness)
    flags = ["rustc", "--edition=2021", "-Copt-level=3", "-Ccodegen-units=1", "-Clto=fat"]
    if not link:
        flags += ["--emit=metadata"]
    rlib = "libmibz2.rlib" if link else "libmibz2.rmeta"
    subprocess.run(flags + ["--cfg", 'feature="out-scratch-flat"', "src/lib.rs",
                            "--crate-name=mibz2", "--crate-type=rlib", "-o", rlib],
                   cwd=dst, check=True)
    extra = ["--cfg", "legacy"] if arm == "legacy" else []
    subprocess.run(flags + extra + [str(build.HERE / "driver.rs"), "--extern", "mibz2=" + rlib,
                                    "-o", "decode" if link else "decode.rmeta"],
                   cwd=dst, check=True)
    print(arm, "witness" if witness else "plain", "linked" if link else "metadata", h, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("arms", nargs="+", choices=ARMS)
    parser.add_argument("--link", action="store_true")
    parser.add_argument("--witness", action="store_true")
    args = parser.parse_args()
    build.TARGET = Path(build.TARGET) / "unforced"
    for name in args.arms:
        prepare(name, args.witness, args.link)
