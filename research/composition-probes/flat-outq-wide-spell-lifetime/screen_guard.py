"""Collect the frozen grid with fail-fast checks of concurrent test logs.

This writes raw rows only. Score separately after successful completion
of the entire correctness suite. No retries on either failure or expiry.
"""
import argparse
from datetime import datetime
from pathlib import Path
import re

import screen


def collect(path, proof, logs, deadline):
    def guard():
        if not (proof.parent / "seams.ok").exists():
            raise SystemExit("STOP until the empty prefix fixture passes")
        for log in logs:
            s = log.read_text()
            if re.search(r"^error(?:\[.*\])?:|^test .* FAILED$|test result: FAILED", s, re.M):
                raise SystemExit(f"Library check failed in {log}, STOP")

    sample = screen.sample

    def checked(*args):
        guard()
        return sample(*args)

    screen.sample = checked
    try:
        screen.measure(path, proof, deadline)
        guard()
    finally:
        screen.sample = sample


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("output", type=Path)
    p.add_argument("proof", type=Path)
    p.add_argument("logs", nargs="+", type=Path)
    p.add_argument("--deadline", type=datetime.fromisoformat, required=True)
    args = p.parse_args()
    if not __debug__:
        p.error("Enable Python assertions")
    collect(args.output, args.proof, args.logs, args.deadline)
