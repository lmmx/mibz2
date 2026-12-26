"""CI dry run of the reviewed i9 comparison. No data, timers or counters."""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "i9"))

from assemble import REPO, read  # noqa: E402
from parity import require  # noqa: E402
from register import plan  # noqa: E402
from roles import FROZEN, LABELS, PLAN, RECIPE, check_role  # noqa: E402
from score import carry, load  # noqa: E402


def dry_run(registered):
    """Have ab itself visit all wrappers using the ordinary grid parser."""
    m = registered["measure"]
    argv = [
        m["ab"],
        "validate",
        "run",
        "target/sq-i9-validate.jsonl",
        "--arms",
        ",".join(m["arms"]),
        "--threads",
        ",".join(map(str, m["threads"])),
        "--rounds",
        str(registered["rounds_per_batch"]),
        "--round-start",
        "0",
        *m["args"],
        *m["files"],
    ]
    check = subprocess.check_output(argv, cwd=REPO, text=True)
    require(check.startswith(f"ab validate: {len(LABELS)} arm(s) for [10]: "), check)
    print(check.strip())


def main():
    os.chdir(REPO)
    pin = read("git", "rev-parse", "HEAD")
    registered, frozen = load(PLAN), load(FROZEN)
    generated = plan(registered["roles"]["candidate"], frozen["design"])
    require(registered == generated, "plan differs from registered protocol")
    registration = carry(registered, pin)
    print(RECIPE, pin, registration, flush=True)
    subprocess.run([sys.executable, "-BS", str(HERE / "i9/test_protocol.py"), "-v"], check=True)
    dry_run(registered)
    seen = set()
    for label in LABELS:
        folder = REPO / "target/sq-i9" / pin / label
        record = json.loads((folder / "parity.json").read_bytes())
        check_role(label, record, frozen)
        seen.add(record["executable"])
        print(label, record["source"], record["executable"])
    require(len(seen) == len(LABELS), "duplicate ab build")
    require(read("git", "rev-parse", "HEAD") == pin, "moved checkout")
    print("Verified pin, protocol, all six binaries, matching machine paths and full argument grid")


if __name__ == "__main__":
    main()
