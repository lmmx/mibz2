"""Synthetic checks of the frozen scorer (no measurement)."""

import json
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import score  # noqa: E402
from score import coop_measure  # noqa: E402

PLAN = json.loads(score.PLAN.read_text())


def records(effect, aa=1.0, seed=1):
    rng = random.Random(seed)
    out = []
    for i in range(PLAN["batches"]):
        cells = coop_measure.expected_cells(PLAN, coop_measure.batch_rounds(PLAN, i))
        samples = []
        for r, f, t, arm, pos in cells:
            w = 0.4 / min(t, 10) * effect(arm, t) * (aa if arm == score.B else 1.0)
            w *= math.exp(rng.gauss(0, 0.01))
            samples.append({"round": r, "position": pos, "arm": arm, "threads": t, "file": f,
                            "wall": w, "cpu": w * t, "rss_kb": 30000 + 500 * t, "hash": "h",
                            "termination": "success", "err": ""})
        out.append({"index": i, "machine": {}, "samples": samples, "effort_seconds": 10.0})
    return out


def test_transfers_and_crossover():
    def effect(arm, t):
        if arm == "cells-workers-cycletape-packed16":
            return 0.93 if t <= 4 else 1.06
        if arm == "cells-workers-chunk8-split16":
            return 0.96
        return 1.0
    out = score.score(PLAN, records(effect))
    assert out["aa_valid"]
    assert out["verdicts"]["cells-workers-chunk8-split16"] == "TRANSFERS", out["verdicts"]
    assert out["verdicts"]["cells-workers-cycletape-packed16"] == "L3-CROSSOVER at 8 threads"


def test_aa_void():
    out = score.score(PLAN, records(lambda a, t: 1.0, aa=1.05))
    assert not out["aa_valid"]
    assert all(v.startswith("VOID") for v in out["verdicts"].values())


def test_regresses_and_inconclusive():
    def effect(arm, t):
        return 1.05 if arm == "cells-workers-cycletape-packed16" else 1.0
    out = score.score(PLAN, records(effect))
    assert out["verdicts"]["cells-workers-cycletape-packed16"] == "REGRESSES"
    assert out["verdicts"]["cells-workers-chunk8-split16"] == "INCONCLUSIVE"


if __name__ == "__main__":
    test_transfers_and_crossover()
    test_aa_void()
    test_regresses_and_inconclusive()
    print("ok")
