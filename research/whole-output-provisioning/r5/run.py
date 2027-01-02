#!/usr/bin/env python3
"""r4's run.py, same arguments, with r5's arms: no `bare` or `once`; `reader`, on v0.5.35; and `api` on
the general route too, where the prototype splits `decode_parallel`'s own assembly in two.
"""

import importlib.util
from pathlib import Path

# (r4's file has this one's name)
_spec = importlib.util.spec_from_file_location(
    "r4_run", Path(__file__).resolve().parents[1] / "r4" / "run.py"
)
r4 = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(r4)

FIVE = ["0.5.35", "api", "into", "plain", "reader"]
r4.ARMS["reader"] = ("base", "reader")
_plan = r4.plan


def plan(name: str, c: Path) -> dict:
    """r4's cells, laps and files; `api` is left out of the sequences at 10 threads, as r4 judged it."""
    return {
        k: ([a for a in FIVE if a != "api" or k not in r4.ORDERS], *v[1:])
        for k, v in _plan(name, c).items()
    }


r4.plan = plan
if __name__ == "__main__":
    r4.main()
