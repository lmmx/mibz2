"""Measure actual fresh attempts in a rotated local comparison."""

import argparse
import hashlib
import json
import os
import re
import subprocess
from pathlib import Path


def run(exe, root, name, n=4, route="forced"):
    """Run a single fresh process and parse its checked transfer receipt."""
    p = subprocess.run(
        [exe, root / (name + ".bz2"), root / (name + ".raw"), str(n), route],
        capture_output=True,
        text=True,
        check=True,
        timeout=120,
    )
    row = json.loads(p.stdout)
    if p.stderr:
        dst, counts = p.stderr.splitlines()
        if not re.fullmatch(r"dst( [0-9]+){4}", dst) or not counts.startswith("counts "):
            raise ValueError(p.stderr)
        row.update(
            zip(
                ["initial", "epochs", "construct", "shrink"], map(int, dst.split()[1:]), strict=True
            )
        )
        row.update(
            zip(
                "tape prefix eager swap lost plan_ns small small_lost program copies extra1 extra2".split(),
                json.loads(counts[7:]),
                strict=True,
            )
        )
    row["ticks"] = row["ut"] + row["st"]
    if (
        row["major"]
        or row["cap"] != row["len"]
        or (route != "public" and not 1 <= row["workers"] <= n)
    ):
        raise ValueError(row)
    return row


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("inputs", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("reps", type=int)
    p.add_argument("names")
    p.add_argument("arms", nargs="+")
    a = p.parse_args()
    arms = {
        k: Path(v) / "target/release/examples/transfer"
        for k, v in (s.split("=", 1) for s in a.arms)
    }
    ids = {k: hashlib.sha256(v.read_bytes()).hexdigest() for k, v in arms.items()}
    with a.output.open("x") as f:
        for name in a.names.split(","):
            for i in range(a.reps):
                order = list(arms)
                j = i % len(order)
                order = order[j:] + order[:j]
                for arm in order:
                    row = run(arms[arm], a.inputs, name)
                    print(
                        json.dumps(
                            dict(
                                name=name,
                                round=i,
                                arm=arm,
                                binary=ids[arm],
                                hz=os.sysconf("SC_CLK_TCK"),
                                **row,
                            )
                        ),
                        file=f,
                        flush=True,
                    )
