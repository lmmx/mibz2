"""Scorer and schedule tests for the boxed-wide-lanes-i9 recipe (no build, no timing)."""

from __future__ import annotations

import itertools
import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent))

import physical as p  # noqa: E402

I9 = {("wikidata", 1): 1.0, ("wikidata", 10): 1.0, ("text", 1): 1.0}


def rows(ratios: dict[str, dict[tuple[str, int], float]], rounds: int = p.ROUNDS, rss: int = 16):
    """Synthetic complete rows: base, and each arm at a fixed ratio to base per cell."""
    out = []
    for r in range(rounds):
        base = 1.0 + 0.01 * (r % 3)
        jitter = 1.0 + 0.001 * ((r * 7) % 5 - 2)
        for corpus, k in next(iter(ratios.values())):
            row = {"round": r, "corpus": corpus, "k": k}
            out.append({**row, "arm": "base", "wall_s": base, "maxrss_kib": 80000})
            for arm, cell in ratios.items():
                wall = base * cell[(corpus, k)] * jitter
                out.append({**row, "arm": arm, "wall_s": wall, "maxrss_kib": 80000 + rss})
    return out


def verdict_of(r1: float, r10: float, rt: float, rss: int = 16) -> str:
    """The frozen verdict for one candidate at synthetic ratios on the three i9 cells."""
    cell = {("wikidata", 1): r1, ("wikidata", 10): r10, ("text", 1): rt}
    cs = p.summarise(rows({"cand": cell}, rss=rss), p.CELLS, p.ROUNDS)
    return p.verdict(cs, vm=False)


def test_williams_orders_balance_position_and_adjacency():
    """Every arm takes every position, and every ordered pair is adjacent, equally often."""
    assert sorted(p.ORDERS) == sorted(itertools.permutations(p.ARMS))
    pos = {(a, i) for o in p.ORDERS for i, a in enumerate(o)}
    assert len(pos) == len(p.ARMS) ** 2
    adj = [(o[i], o[i + 1]) for o in p.ORDERS for i in range(len(o) - 1)]
    assert len(set(adj)) == 6 and all(adj.count(x) == 2 for x in adj)
    assert p.ROUNDS % len(p.ORDERS) == 0
    plan = p.schedule(p.CELLS, p.ROUNDS)
    assert all(s["cells"] == p.CELLS and sorted(s["order"]) == sorted(p.ARMS) for s in plan)


def test_go_stop_inconclusive():
    """Each branch of the frozen rule."""
    assert verdict_of(0.95, 0.99, 1.0) == "GO"
    assert verdict_of(1.00, 0.99, 1.0) == "STOP"
    assert verdict_of(0.95, 1.02, 1.0) == "STOP"
    assert verdict_of(0.95, 0.99, 1.05) == "STOP"
    assert verdict_of(0.985, 0.99, 1.0) == "INCONCLUSIVE"
    assert verdict_of(0.95, 0.99, 1.0, rss=4096) == "INCONCLUSIVE"


def test_combine():
    """GO if any candidate GOes, STOP only if every one STOPs; VOID and SCREEN pass through."""
    assert p.combine({"cand": "STOP", "candu": "GO"}) == "GO"
    assert p.combine({"cand": "STOP", "candu": "STOP"}) == "STOP"
    assert p.combine({"cand": "STOP", "candu": "INCONCLUSIVE"}) == "INCONCLUSIVE"
    assert p.combine({"cand": "GO", "candu": "VOID (x)"}) == "VOID (x)"
    assert p.combine({"cand": "SCREEN (VM: no verdict)", "candu": "x"}).startswith("SCREEN")


def test_vm_never_decides():
    """A VM screen never yields GO or STOP."""
    cell = {("wikidata", 1): 0.9, ("text", 1): 1.0}
    cs = p.summarise(rows({"cand": cell}), p.VM_CELLS, p.ROUNDS)
    assert p.verdict(cs, vm=True).startswith("SCREEN")


def test_incomplete_pairs_void():
    """A missing pair voids the run."""
    data = [
        r
        for r in rows({"cand": I9})
        if not (r["round"] == 3 and r["arm"] == "cand" and r["k"] == 10)
    ]
    with pytest.raises(p.InvalidRun):
        p.summarise(data, p.CELLS, p.ROUNDS)


def test_score_writes_outcome(tmp_path: Path):
    """score() writes the combined verdict first, then each candidate's."""
    (tmp_path / "plan.json").write_text(
        json.dumps({"vm": False, "rounds": p.ROUNDS, "cells": p.CELLS})
    )
    good = {("wikidata", 1): 0.95, ("wikidata", 10): 0.99, ("text", 1): 1.0}
    bad = {("wikidata", 1): 1.05, ("wikidata", 10): 1.0, ("text", 1): 1.0}
    data = rows({"cand": bad, "candu": good})
    (tmp_path / "rows.jsonl").write_text("".join(json.dumps(r) + "\n" for r in data))
    assert p.score(tmp_path) == 0
    lines = (tmp_path / "outcome.txt").read_text().splitlines()
    assert lines[0] == "GO"
    assert lines[1].endswith(": STOP") and lines[5].endswith(": GO")
