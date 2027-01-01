#!/usr/bin/env python3
"""Run deterministic Valgrind Cachegrind (2 MiB and 16 MiB L3) with branch-sim on a probe binary."""
from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def parse_cg_totals(text: str) -> dict[str, int]:
    out: dict[str, int] = {}
    for line in text.splitlines():
        m = re.match(r"==\d+==\s+(I\s+refs|D\s+refs|D1\s+misses|LLd\s+misses|LL\s+misses|Branches|Mispredicts):\s+([\d,]+)", line)
        if m:
            out[re.sub(r"\s+", " ", m.group(1))] = int(m.group(2).replace(",", ""))
    return out


def parse_cg_annotated(cg_out: Path) -> dict[str, int]:
    # Extract DLmr / DLmw / Ir / Bcm from cg_out summary line
    summary = {}
    events = []
    for line in cg_out.read_text().splitlines():
        if line.startswith("events:"):
            events = line.split()[1:]
        elif line.startswith("summary:"):
            vals = [int(x) for x in line.split()[1:]]
            summary = dict(zip(events, vals))
    return summary


def run_one(exe: Path, arm: str, corpus: Path, threads: int, ll: str, tag: str, out_len: int | None = None) -> dict[str, int]:
    cg_out = Path(f"/tmp/cg-{tag}.out")
    cmd = [
        "valgrind", "--tool=cachegrind",
        "--cache-sim=yes",
        "--branch-sim=yes",
        f"--LL={ll}",
        f"--cachegrind-out-file={cg_out}",
        str(exe), arm, str(corpus), str(threads), "1",
    ]
    if out_len is not None and arm == "cachegrind-dw":
        cmd.append(str(out_len))
    subprocess.run(cmd, capture_output=True, text=True, check=True)
    summary = parse_cg_annotated(cg_out)
    cg_out.unlink(missing_ok=True)
    return summary


def main() -> None:
    exe = Path(sys.argv[1])
    corpus = Path(sys.argv[2])
    threads = int(sys.argv[3]) if len(sys.argv) > 3 else 4
    arms = sys.argv[4:] if len(sys.argv) > 4 else ["cachegrind-lent", "cachegrind-dw"]
    # Get exact decoded length outside Valgrind
    out_len = None
    if "cachegrind-dw" in arms:
        probe = subprocess.check_output([str(exe), "lent-end", str(corpus), "1", "1"], text=True)
        out_len = json.loads(probe.strip())["bytes"]
    print(f"Cachegrind: exe={exe} corpus={corpus.name} threads={threads} out_len={out_len}")
    print(f"{'arm':18s} {'LL':14s} | {'Ir':>14s} {'Bcm':>12s} {'D1mr':>12s} {'DLmr':>12s} {'DLmw':>12s}")
    print("-" * 102)
    for ll in ["2097152,16,64", "16777216,16,64"]:
        for arm in arms:
            tag = f"{arm}-{ll.split(',')[0]}"
            s = run_one(exe, arm, corpus, threads, ll, tag, out_len)
            print(
                f"{arm:18s} {ll:14s} | "
                f"{s.get('Ir', 0):14,} {s.get('Bcm', 0):12,} "
                f"{s.get('D1mr', 0):12,} {s.get('DLmr', 0):12,} {s.get('DLmw', 0):12,}"
            )


if __name__ == "__main__":
    main()
