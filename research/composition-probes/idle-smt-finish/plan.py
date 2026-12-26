"""The two registered grids, one definition for the runner and the scorer.

`lifecycle` is the ten-worker question. `smt` is the high-thread-count question: twenty threads on ten cores.
A cell is (build, corpus): its arms, and `every`, so that a cell with every=2 runs in each second round.
"""

SETTLE_S = 2.0
PRESPIN_MS = 100
CORES = 10

# corpus: (decoded bytes, the checksum of them that probe/bracket/mod.rs takes); the values are #4104's
CORPORA = {
    "x4": (838_800_784, "d5cc8377f4962d85"),
    "x1": (209_700_196, "38e3c98a3b10adaa"),
    "distinct": (2_671_200_000, "2a10661524dd5a48"),
    "text": (55_563_809, "63173e79debcba04"),
    "random": (32_000_000, "65c84b44c938296c"),
    "records": (38_400_000, "a741fede072f0b1e"),
    "runs": (40_000_041, "a327f45b255193ca"),
    "pattern": (78_400_000, "2e0da7c4ee9eb525"),
}
WIKIDATA = ("x4", "x1", "distinct")
FILES = {"x4": "wikidata-x4", "x1": "wikidata", "distinct": "wikidata-distinct"}

FOUR = ("base", "life", "t16", "life_t16")
EIGHT = ("ship", "free0", "free6", "free10", "pin0", "shadow", "sib10", "cores10")

# Read by no verdict, so a run of it that fell short costs its own comparisons a round and nothing else
CONTROL_ONLY = {"shadow"}

# arm: (planners, finishers, shadows, pinned threads), what a record of it must say
SMT_SHAPE = {
    "free0": (CORES, 0, 0, 0),
    "free6": (CORES, 6, 0, 0),
    "free10": (CORES, CORES, 0, 0),
    "pin0": (CORES, 0, 0, CORES),
    "shadow": (CORES, 0, CORES, 2 * CORES),
    "sib10": (CORES, CORES, 0, 2 * CORES),
    "cores10": (CORES, CORES, 0, 2 * CORES),
}

GRIDS = {
    "lifecycle": {
        "rounds": 48,
        "cells": {
            ("default", "x4"): (FOUR, 1),
            ("jcc32", "x4"): (FOUR, 1),
            ("default", "x1"): (FOUR, 2),
            ("default", "text"): (FOUR, 1),
            ("default", "random"): (FOUR, 1),
            ("default", "records"): (FOUR, 2),
            ("default", "runs"): (FOUR, 2),
            ("default", "pattern"): (FOUR, 3),
            ("default", "distinct"): (FOUR, 5),
        },
    },
    "smt": {
        "rounds": 48,
        "cells": {
            ("default", "x4"): (EIGHT, 1),
            ("jcc32", "x4"): (("ship", "free10", "pin0", "sib10"), 1),
            ("default", "x1"): (("ship", "free0", "free10"), 2),
            ("default", "text"): (("ship", "free0", "free10"), 1),
            ("default", "random"): (("ship", "free10"), 1),
            ("default", "records"): (("ship", "free10"), 2),
            ("default", "distinct"): (("ship", "free10"), 4),
        },
    },
}


def rounds(grid, every):
    return range(0, GRIDS[grid]["rounds"], every)


def order(arms, visit):
    """Every arm leads equally often over successive visits; each other block of visits is reversed."""
    k = visit % len(arms)
    a = [*arms[k:], *arms[:k]]
    return a[::-1] if visit // len(arms) % 2 else a


def verifications(grid):
    """Every (build, arm, corpus) whose whole output is hashed before anything is timed"""
    return [(b, a, c) for (b, c), (arms, _) in GRIDS[grid]["cells"].items() for a in arms]


def calls(grid):
    return sum(len(a) * len(rounds(grid, ev)) for a, ev in GRIDS[grid]["cells"].values())
