"""Small-column check of the left (flush-left) move as transcribed in two_handed.rs: the explicit
update agrees with the mirror construction of the journal's two_handed_check.py after every move of
random two-handed schedules, and the explicit free test (new boundary already a boundary of the other
tiling) agrees with 'landing in the footprint'.

Usage: python3 left_step_check.py JOURNAL_DIR   (docs/journal/2026-12-08-routing-and-spelling)
"""

import random, sys

sys.path.insert(0, sys.argv[1])
from rauzy_lane_packet_check import moves, step, Band, footprint
from rauzy_pieces import single_cycle_columns
from two_handed_check import mirror, apply


def left_moves(b):
    ts = {x.top: i for i, x in b.items()}
    bs = {x.bottom: i for i, x in b.items()}
    return [
        (ts[c], bs[c])
        for c in sorted(ts.keys() & bs.keys())
        if ts[c] != bs[c] and b[ts[c]].width != b[bs[c]].width
    ]


def left_step(b, mv):
    """Explicit update; returns (new bands, new boundary point, side of it)."""
    i, j = mv
    a, bb = b[i], b[j]
    c = dict(b)
    if a.width > bb.width:  # B's image is the head of A's top
        q = a.bottom + bb.width
        c[j] = Band(bb.top, a.bottom, bb.width)
        c[i] = Band(a.top + bb.width, a.bottom + bb.width, a.width - bb.width)
        return c, q, "bottom"
    q = bb.top + a.width  # A's top is the head of B's image
    c[i] = Band(bb.top, a.bottom, a.width)
    c[j] = Band(bb.top + a.width, bb.bottom + a.width, bb.width - a.width)
    return c, q, "top"


def ends(b, side):
    return (
        {x.top + x.width for x in b.values()}
        if side == "top"
        else {x.bottom + x.width for x in b.values()}
    )


if __name__ == "__main__":
    rng = random.Random(13)
    nmoves = nfree = 0
    for col, b0 in single_cycle_columns(((2, 12), (3, 8), (4, 7))):
        N = len(col)
        for _ in range(2):
            b = dict(b0)
            while True:
                ms = [("R", m) for m in moves(b)] + [("L", m) for m in left_moves(b)]
                if not ms:
                    break
                side, m = rng.choice(ms)
                if side == "L":
                    want = apply(b, N, ("L", m))
                    got, q, s = left_step(b, m)
                    assert got == want, (col, b, m)
                    # free test: the new boundary is already a boundary (end) of the other tiling
                    other = "top" if s == "bottom" else "bottom"
                    free = q in ends(b, other)
                    assert free == (q in footprint(b)), (col, b, m)
                    nmoves += 1
                    nfree += free
                    b = got
                else:
                    step(b, m)
            assert len(b) == 1
    print(
        f"left moves checked: {nmoves} ({nfree} free); explicit update == mirror construction; free test == footprint test"
    )
