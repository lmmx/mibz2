"""Collect unique Rust libtest dispositions, including unfinished batches."""
import argparse
import re
import sys
from pathlib import Path


def collect(inventory, logs):
    tests = [t.removesuffix(": test") for t in inventory.splitlines() if t.endswith(": test")]
    assert len(tests) == len(set(tests)) == 288, "wrong test binary"
    statuses = {}
    for path in logs:
        matches = re.findall(r"^test (\S+)(?: - should panic)? \.\.\. (ok|ignored|FAILED)\b", path.read_text(), re.M)
        assert matches, f"no test results in {path}"
        for name, status in matches:
            if name not in tests or statuses.setdefault(name, status) != status:
                raise ValueError(f"unexpected or conflicting result for {name}")
    print("name\tstatus")
    counts = {}
    for name in tests:
        state = statuses.get(name, "unobserved")
        counts[state] = counts.get(state, 0) + 1
        print(name, state, sep="\t")
    print(counts, file=sys.stderr)
    if any(key in counts for key in ("FAILED", "unobserved")):
        raise SystemExit(1)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("inventory", type=Path, help="output of the test binary's --list")
    ap.add_argument("logs", nargs="+", type=Path, help="libtest default serial output")
    args = ap.parse_args()
    collect(args.inventory.read_text(), args.logs)
