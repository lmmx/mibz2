"""Instruction count only for the guard named in PATTERN.md. No wall or rescoring."""

import hashlib
from pathlib import Path
import re
import subprocess
import sys
import tempfile

RESULTS = Path(__file__).resolve().parent / "results"


def pin(path, evidence):
    """Match the exact VM executable or scale-16 input used for the stored prices."""
    sha = hashlib.sha256(path.read_bytes()).hexdigest()
    if sha not in (RESULTS / evidence).read_text():
        raise ValueError(f"{path} does not match {evidence}")
    return sha


def count(exe, input_path, mode):
    """Count the whole child including output delivery, startup, file input and drop."""
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "counts"
        line = subprocess.check_output(
            [
                "valgrind",
                "--tool=callgrind",
                "--branch-sim=no",
                "--cache-sim=no",
                "--compress-strings=no",
                "--error-exitcode=2",
                f"--callgrind-out-file={out}",
                str(exe),
                str(input_path),
                "read",
                "0",
                mode,
            ],
            text=True,
        )
        if line.rstrip().split("\t")[-1] != "78400000":
            raise ValueError("unexpected output size")
        data = out.read_text()
        assert re.search(r"^events: Ir\s*$", data, re.M)
        ir = int(re.search(r"^summary: (\d+)\s*$", data, re.M)[1])
        kernels = set()
        for symbol in re.findall(r"^fn=(.*)$", data, re.M):
            if "mibz2" in symbol and re.search("avx2|clmul|ranks::front", symbol):
                kernels.add(symbol)
        if not kernels:
            raise ValueError("no active SIMD symbol in profile")
        return ir, sorted(kernels)


if __name__ == "__main__":
    builds, inputs = map(Path, sys.argv[1:])
    print(subprocess.check_output(["valgrind", "--version"], text=True).strip())
    source = inputs / "pattern.bz2"
    print("pattern", pin(source, "inputs.sha256"))
    for layout in ("default", "jcc"):
        by_arm = {}
        for variant in ("base", "lazy"):
            path = builds / f"{variant}-{layout}/release/examples/seqprobe"
            sha = pin(path, "machine.txt")
            n, active = count(path, source, "0" if variant == "base" else "3")
            print(layout, variant, sha, n, "Ir", flush=True)
            for fn in active:
                print(" ", fn)
            by_arm[variant] = n
        print(layout, "ratio", f"{by_arm['lazy'] / by_arm['base']:.7f}")
