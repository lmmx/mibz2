#!/usr/bin/env python3
"""jlr_possible.py: T.possible tests of the V4 signature (join-log-replay-V4) on #4010's exhaustive small suite.

JoinLog(block) is defined from the reference artefacts of a small block exactly as V4 builds it: the strips of the
block's column (threshold = the block's limit, primary row cut out), the shipped node build, the V4 elimination on a
fresh tape, and the log of (wx, wy) handle pairs in creation order. T.possible(reads, writes) is False when two
small blocks agree on `reads` (and the header) but differ on `writes`: a False is a PROVED refutation of the
signature on the suite, a True only says the suite does not refute it.

    python3 jlr_possible.py     # about a minute; prints the three tests
"""
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parents[1]))
import jlr_check as J  # noqa: E402
import tools as T  # noqa: E402


def joinlog(env, b):
    L = list(b.col)
    st = J.strips_lim(L, b.primary, b.limit)
    if not st:
        return ()
    A, ns, widest = J.arena_from_strips(st, len(L))
    v, limit = J.fresh_tape(J.FLAT_SPACE + 64, 1)
    tr = []
    r = J.eliminate(A, len(L), v, limit, 256, "v4", rec=False, trace=tr)
    return tuple((lx, ly) for (lx, ly, _w, _sb, _inl, _mem) in r["joins"])


def main():
    ex = {"JoinLog": joinlog}
    tests = [(["Arena"], ["JoinLog"]), (["Arena", "JoinLog"], ["Induced"]), (["JoinLog"], ["Induced"]),
             (["Induced"], ["JoinLog"])]
    for reads, writes in tests:
        print(f"T.possible({reads}, {writes}) = {T.possible(reads, writes, extra=ex)}", flush=True)


if __name__ == "__main__":
    main()
