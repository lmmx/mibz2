"""Shared, build-free tools of the synthesis search (paid-inversion-climb/synth). Reuses #4010's
holes.py and the bulk-operation enumerator unchanged; adds no price of its own.

    import sys; sys.path.insert(0, "research/explorations/paid-inversion-climb/synth")
    import tools as T
    T.HOLES                      # 234 signatures from #4010 results/holes.json (possible, budgets, units)
    T.hole(["Strips"], ["Bands"])                     # its row: budget_direct, unit, ns_per_unit ...
    T.budget(["Strips"], ["Bands"])                   # recomputed by the enumerator, x1 ms, 10t_direct
    T.possible(["ThinQ"], ["Tour"])                   # False: refuted on the exhaustive small suite
    T.possible(["Tour"], ["X"], extra={"X": fn})      # with a NEW artefact X = fn(env, block) defined
                                                      #   from the reference artefacts of a small block
    T.N                          # x1 counts on the 233 Open blocks (n, syms, runs, m, strips, bands)
    T.STAGE_MS                   # direct-route stage CPU ms x1 (the ratchet's starting point)
    T.FLOORS                     # first touch, CRC, stores: ms x1 every Output writer pays
    T.atlas()                    # measured primitive prices (ns at ten threads, i9 atlas)
    from load import blocks, load   # the captures (../captures/load.py)

A budget is a forecast from fitted prices, not a bound; `possible` can refute a signature, never prove
it. Keep PROVED, PRICED and UNKNOWN separate (README.md).
"""
import functools
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[3]
HOLES_DIR = ROOT / "research/explorations/synth-operation-holes"
sys.path[:0] = [str(HOLES_DIR), str(ROOT / "research/explorations/bulk-operation-synthesis"),
                str(ROOT / "research/cost-map"), str(HERE.parent / "captures")]

HOLES = json.loads((HOLES_DIR / "results/holes.json").read_text())["holes"]
STAGE_MS = json.loads((HOLES_DIR / "results/holes.json").read_text())["routes"]["direct"]["stages"]
TOTAL_MS = 352.677
BAR_MS = 10.58
N = dict(n=209_697_662, syms=24_970_771, runs=16_320_934, m=26_567_581, strips=755_021, bands=827_858)
FLOORS = {"first_touch": 41.34, "crc": 10.09, "stores": 3.56}


def hole(reads, writes):
    r, w = sorted(reads), sorted(writes)
    for h in HOLES:
        if sorted(h["reads"]) == r and sorted(h["writes"]) == w:
            return h
    return None


@functools.lru_cache(maxsize=None)
def _holes():
    import holes  # noqa: E402  (imports the enumerator and builds its reference programs)
    return holes


@functools.lru_cache(maxsize=None)
def _route(mode="10t_direct"):
    return _holes().Route(mode)


def budget(reads, writes, mode="10t_direct"):
    r = _route(mode)
    return round(r.saved(list(reads), list(writes)) - r.bar, 2)


@functools.lru_cache(maxsize=None)
def _small():
    h = _holes()
    out = []
    for b in h.blocks.exhaustive_suite():
        env = {**h.dsl.execute_program(h.CHAIN, b, h.OPS)[0], "header": (b.primary, b.limit)}
        out.append((env, b))
    return out


def possible(reads, writes, extra=None):
    """False if two exhaustive small blocks agree on `reads` (and the header) but differ on `writes`.
    `extra` maps new artefact names to fn(env, block) -> hashable value."""
    envs = []
    for env, b in _small():
        e = dict(env)
        for k, f in (extra or {}).items():
            e[k] = f(env, b)
        envs.append(e)
    return _holes().possible(list(reads), list(writes), envs)


def atlas():
    return json.loads((ROOT / "research/cost-map/results/i9-prices.json").read_text())["atlas_primitives"]
