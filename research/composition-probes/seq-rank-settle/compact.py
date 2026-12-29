"""Locate the stock compact MTF kernel on the six measured reader executables."""

from pathlib import Path
import subprocess
import sys

from small_rss import digest
from upstream import HERE


def check(root):
    """Check identity before reading addresses. A mnemonic digest does not cover operands."""
    import hashlib

    name = "mibz2::mtf::mtf_avx2_compact"
    print("layout variant address mod64 size mnemonics sha256_mnemonics")
    for line in (HERE / "results/small-peak-exes.txt").read_text().splitlines():
        layout, variant, sha = line.split()
        exe = root / f"{variant}-{layout}/release/examples/seqprobe"
        if digest(exe) != sha:
            raise ValueError(exe)
        nm = subprocess.check_output(["nm", "-C", "-S", "--defined-only", exe], text=True)
        (symbol,) = [r for r in nm.splitlines() if r.endswith(" " + name)]
        addr, size = (int(n, 16) for n in symbol.split()[:2])
        text = subprocess.check_output(
            [
                "objdump",
                "-d",
                "-C",
                "-M",
                "intel",
                "--no-show-raw-insn",
                "--disassemble=" + name,
                exe,
            ],
            text=True,
        )
        ops = [r.split()[1] for r in text.splitlines() if ":\t" in r]
        if len(ops) < 100:
            raise ValueError(exe)
        print(
            layout,
            variant,
            hex(addr),
            addr % 64,
            size,
            len(ops),
            hashlib.sha256(" ".join(ops).encode()).hexdigest(),
        )


if __name__ == "__main__":
    check(Path(sys.argv[1]))
