"""Scorer and schedule tests for the boxed-wide-lanes-i9 recipe (no build, no timing)."""

from __future__ import annotations

import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent))

import physical as p  # noqa: E402


def rows(ratios: dict[tuple[str, int], float], rounds: int = p.ROUNDS, rss: int = 16):
    """Synthetic complete paired rows with a fixed cand/base ratio per cell."""
    out = []
    for (corpus, k), ratio in ratios.items():
        for r in range(rounds):
            base = 1.0 + 0.01 * (r % 3)
            jitter = 1.0 + 0.001 * ((r * 7) % 5 - 2)
            out.append(
                {
                    "round": r,
                    "arm": "base",
                    "corpus": corpus,
                    "k": k,
                    "wall_s": base,
                    "maxrss_kib": 80000,
                }
            )
            out.append(
                {
                    "round": r,
                    "arm": "cand",
                    "corpus": corpus,
                    "k": k,
                    "wall_s": base * ratio * jitter,
                    "maxrss_kib": 80000 + rss,
                }
            )
    return out


def verdict_of(r1: float, r10: float, rt: float, rss: int = 16) -> str:
    """The frozen verdict for synthetic ratios on the three i9 cells."""
    cs = p.summarise(
        rows({("wikidata", 1): r1, ("wikidata", 10): r10, ("text", 1): rt}, rss=rss),
        p.CELLS,
        p.ROUNDS,
    )
    return p.verdict(cs, vm=False)


def test_schedule_alternates_and_covers_every_cell():
    """Rounds alternate AB/BA and carry every cell."""
    plan = p.schedule(p.CELLS, 4)
    assert [s["order"] for s in plan] == [["base", "cand"], ["cand", "base"]] * 2
    assert all(s["cells"] == p.CELLS for s in plan)


def test_go_stop_inconclusive():
    """Each branch of the frozen rule."""
    assert verdict_of(0.95, 0.99, 1.0) == "GO"
    assert verdict_of(1.00, 0.99, 1.0) == "STOP"
    assert verdict_of(0.95, 1.02, 1.0) == "STOP"
    assert verdict_of(0.95, 0.99, 1.05) == "STOP"
    assert verdict_of(0.985, 0.99, 1.0) == "INCONCLUSIVE"
    assert verdict_of(0.95, 0.99, 1.0, rss=4096) == "INCONCLUSIVE"


def test_vm_never_decides():
    """A VM screen never yields GO or STOP."""
    cs = p.summarise(rows({("wikidata", 1): 0.9, ("text", 1): 1.0}), p.VM_CELLS, p.ROUNDS)
    assert p.verdict(cs, vm=True).startswith("SCREEN")


def test_incomplete_pairs_void():
    """A missing pair voids the run."""
    data = [
        r
        for r in rows({("wikidata", 1): 0.95, ("wikidata", 10): 0.99, ("text", 1): 1.0})
        if not (r["round"] == 3 and r["arm"] == "cand")
    ]
    with pytest.raises(p.InvalidRun):
        p.summarise(data, p.CELLS, p.ROUNDS)


def test_score_writes_outcome(tmp_path: Path):
    """score() writes the verdict first in outcome.txt."""
    (tmp_path / "plan.json").write_text(
        json.dumps({"vm": False, "rounds": p.ROUNDS, "cells": p.CELLS})
    )
    data = rows({("wikidata", 1): 0.95, ("wikidata", 10): 0.99, ("text", 1): 1.0})
    (tmp_path / "rows.jsonl").write_text("".join(json.dumps(r) + "\n" for r in data))
    assert p.score(tmp_path) == 0
    assert (tmp_path / "outcome.txt").read_text().startswith("GO\n")
