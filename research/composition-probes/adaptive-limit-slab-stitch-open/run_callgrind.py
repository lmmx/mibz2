#!/usr/bin/env python3
"""Deterministic Valgrind Callgrind (L1d 32K / L2 256K / L3 2M) profiler for probe arms."""
import re
import subprocess
import sys
from pathlib import Path


def parse_summary(path: Path) -> dict[str, int]:
    txt = path.read_text()
    ev_m = re.search(r"^events:\s+(.*)$", txt, re.M)
    sm_m = re.search(r"^summary:\s+(.*)$", txt, re.M)
    assert ev_m and sm_m, f"missing summary in {path}"
    evs = ev_m.group(1).split()
    vals = [int(x) for x in sm_m.group(1).split()]
    return dict(zip(evs, vals))


def main() -> None:
    if len(sys.argv) < 5:
        print(
            "Usage: run_callgrind.py <binary> <corpus.bz2> <out_dir> <arm1,arm2,...>",
            file=sys.stderr,
        )
        sys.exit(2)
    bin_path = sys.argv[1]
    corpus = sys.argv[2]
    out_dir = Path(sys.argv[3])
    out_dir.mkdir(parents=True, exist_ok=True)
    arms = sys.argv[4].split(",")

    print("arm\tcache\tIr\tD1mr\tD1mw\tDLmr\tDLmw")
    for arm in arms:
        for label, ll in [("L2_256K", "262144,4,64"), ("L3_2M", "2097152,16,64")]:
            out_f = out_dir / f"cg_{arm}_{label}.out"
            cmd = [
                "valgrind",
                "--tool=callgrind",
                "--cache-sim=yes",
                "--I1=32768,8,64",
                "--D1=32768,8,64",
                f"--LL={ll}",
                f"--callgrind-out-file={out_f}",
                bin_path,
                "single",
                corpus,
                arm,
            ]
            subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            d = parse_summary(out_f)
            print(
                f"{arm}\t{label}\t{d['Ir']}\t{d['D1mr']}\t{d['D1mw']}\t{d['DLmr']}\t{d['DLmw']}",
                flush=True,
            )


if __name__ == "__main__":
    main()
