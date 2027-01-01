#!/usr/bin/env python3
"""What a file's processor time should be, from other files' (README.md). Nothing here reads a clock.

A cell is a contract at a thread count. Its model is `a x priced + b x refused`: `priced` is the file's counts at the
published 0.5.42 stage prices, `refused` its blocks that the open kernel turns away. `a` and `b` are fitted to the cell's
known files, each weighed by its own time. `plain` is the same without `b`."""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path[:0] = [str(HERE.parent / "critical-path-model"), str(ROOT / "research/cost-map/recalibration")]
import predict as P  # noqa: E402

PLAN = json.loads((HERE / "plan.json").read_text())
CELLS = [("one", 1), *((c, t) for c in PLAN["contracts"] for t in PLAN["threads"])]

APART = {tuple(c) for c in PLAN["cells_apart"]}  # timed and reported, never in the verdict: one worker runs another kernel


def table(contract: str, threads: int) -> dict:
    """The published stage prices of the route this cell runs"""
    return P.CALIBRATION["modes"]["one" if contract == "one" else P.ROUTE[P.topology(contract, threads)[0]]]["stages"]


def features(contract: str, threads: int, blocks: list[dict]) -> dict:
    """`blocks` are counts.rs's rows, as numbers"""
    n = {k: sum(b[k] for b in blocks) for k in blocks[0]}
    n["bytes"] = n["bits"] / 8
    stages = table(contract, threads).values()
    return {"priced_ms": sum(s["user_ns_per_unit"] * n[s["unit"]] + s["kernel_ns_per_byte"] * n["out"] for s in stages) / 1e6,
            "refused": sum(map(P.is_refused, blocks))}


def fit(points: list[tuple[dict, float]], path: bool) -> tuple[float, float]:
    """Least squares of the relative error, so that a large file weighs what a small one does"""
    u = [(f["priced_ms"] / y, f["refused"] / y) for f, y in points]
    aa, ab, bb = (sum(x[i] * x[j] for x in u) for i, j in ((0, 0), (0, 1), (1, 1)))
    a0, b0 = (sum(x[i] for x in u) for i in (0, 1))
    det = aa * bb - ab * ab
    if not path or bb == 0 or det < 1e-12 * aa * bb:
        return a0 / aa, 0.0
    return (a0 * bb - b0 * ab) / det, (b0 * aa - a0 * ab) / det


def says(k: tuple[float, float], f: dict) -> float:
    return k[0] * f["priced_ms"] + k[1] * f["refused"]


def flat(cpu: dict, without: str | None = None) -> float:
    """A rival that reads no counts: what the other December files took on average. x4 is another corpus"""
    got = [v for f, v in cpu.items() if f not in ("x4", without)]
    return sum(got) / len(got)


def left_out(features_: dict, cpu: dict, path: bool) -> dict[str, float]:
    """Each known file's processor time from the others'"""
    return {x: says(fit([(features_[f], cpu[f]) for f in cpu if f != x], path), features_[x]) for x in cpu}
