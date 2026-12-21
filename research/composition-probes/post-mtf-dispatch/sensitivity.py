"""Check the paid grid's sensitivity to deletion of each reversed pair. No timing."""
import argparse
import hashlib
import json
from pathlib import Path
import re
from statistics import median
import subprocess

import integrated
import oracle
import screen

GRID = Path(__file__).resolve().parent / "paired"
NAMES = ("<mibz2::bwt::Segmented as mibz2::bwt::InverseBwt>::invert_in_place",
         "mibz2::bwt::room_segments::<32, 1, true>",
         "mibz2::rle::unrle_avx2_2load", "mibz2::crc::clmul_update")
ARMS = {"base": "base", "RBS": "star", "RBSD": "route"}


def command(*args):
    return subprocess.check_output(args, text=True)


def shape(path):
    syms = {}
    for line in command("nm", "-nSC", path).splitlines():
        fields = line.split(None, 3)
        if len(fields) == 4 and fields[3] in NAMES:
            name = fields[3]
            assert name not in syms and fields[2].lower() == "t"
            syms[name] = int(fields[0], 16), int(fields[1], 16)
    assert set(syms) == set(NAMES)
    out = {}
    for name in NAMES:
        start, size = syms[name]
        body = command("objdump", "-dCw", "--no-show-raw-insn", f"--start-address={start}",
                       f"--stop-address={start+size}", path)
        lines = []
        for addr, insn in re.findall(r"^\s*([0-9a-f]+):\s+(.+)$", body, re.MULTILINE):
            # Keep relative instruction offsets, branch labels (including
            # internal target offsets), registers, immediates and padding.
            # Symbolic calls/jumps omit absolute destination addresses.
            # RIP operands omit linker displacements and data annotations.
            off = int(addr, 16) - start
            if "(%rip)" in insn:
                insn = re.sub(r"-?0x[0-9a-f]+\(%rip\)", "(%rip)", insn.split("#")[0]).rstrip()
            insn = re.sub(r"^(\S+\s+)[0-9a-f]+ (?=<)", r"\1", insn)
            lines.append(f"{off:04x} {insn}")
        assert len(lines) > 10 and lines[0].startswith("0000 ")
        out[name] = size, lines, start
    return out


def compare(layout, work, clocks):
    builds = json.loads((GRID / "builds.json").read_text())
    audit = json.loads((clocks / "audit.json").read_text())
    assert audit["pin"] == "5013760c8fb5fc0fb286a0b7ed598c8e3904c1a4"
    results = {}
    for key, arm in ARMS.items():
        probe = work / layout / key / "block_screen"
        clock = layout[0] + "_" + arm
        assert screen.sha(probe) == builds[f"{layout}/{key}"]["exe"]
        assert screen.sha(clocks / clock) == audit["arms"][clock]["sha256"]
        results["probe_" + arm] = shape(probe)
        results["clock_" + arm] = shape(clocks / clock)
    for name in NAMES:
        variants = {k: v[name] for k, v in results.items()}
        size, lines, _ = variants["probe_base"]
        assert all(v[:2] == (size, lines) for v in variants.values()), (layout, name)
        digest = hashlib.sha256("\n".join(lines).encode()).hexdigest()
        print(layout, name, size, digest, {k: v[2] % 64 for k, v in variants.items()})


def sensitivity(layout):
    data, _ = oracle.load(GRID, layout)
    order = list(screen.order(screen.ARMS))
    assert len(order) == 12 and all(order[i] == order[i+1][::-1] for i in range(0, 12, 2))
    print(layout, "file route/star [min max] route/base [min max] star/base [min max]")
    for file in screen.BLOCKS:
        blocks = [arms for b, arms in data.items() if b.file == file]
        # Preserve original blocks. Recompute all three totals on the
        # same ten sweeps, then divide. -1 retains all twelve.
        totals = [{k: sum(median(t for i, t in enumerate(b[k]) if i // 2 != omit)
                          for b in blocks) for k in ARMS} for omit in range(-1, 6)]
        row = []
        for a, b in (("RBSD", "RBS"), ("RBSD", "base"), ("RBS", "base")):
            full, *deletions = [times[a] / times[b] for times in totals]
            row.append(f"{full:.4f} [{min(deletions):.4f} {max(deletions):.4f}]")
        print(layout, file, *row)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires Python assertions")
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--binaries", nargs=2, type=Path, metavar=("PAIRED_WORK", "CLOCK_DIR"))
    args = ap.parse_args()
    integrated.configure("2a8961ca5d2b7d048f633b2a1a71f76ca517542b")
    assert list(ARMS) == screen.ARMS
    for build in screen.BUILDS:
        sensitivity(build)
        if args.binaries:
            compare(build, *args.binaries)
