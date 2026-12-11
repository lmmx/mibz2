"""Audit the interval charges used in Seat B's three-start lower bound."""

from contextlib import redirect_stdout
from fractions import Fraction
from io import StringIO
from pathlib import Path
from runpy import run_path


PROBES = Path(__file__).resolve().parents[2]
SEAT_C = PROBES / "exchange-seat-c/three-start-orientation/verify.py"
P = Fraction(3, 128)


def check_geometry():
    # The pattern repeats every 64 pairs. An interval of diameter three
    # cannot meet a protected parent zone and a child wall simultaneously.
    for start in range(64):
        sites = range(start, start + 4)
        hits_parent = any(5 <= x % 32 <= 26 for x in sites)
        hits_child = any(30 <= x % 64 <= 33 for x in sites)
        assert not (hits_parent and hits_child)
    windows = 0
    for order in range(9, 19):
        pairs = 2 ** (order - 1)
        child_cells = set()
        parent_cells = set()
        for b in range(1, pairs // 64 - 1):
            child = 64 * b
            parents = [32 * b, pairs // 2 + 32 * b]
            wall = range(child + 30, child + 34)
            assert child not in child_cells
            child_cells.add(child)
            for side, parent in enumerate(parents):
                assert parent not in parent_cells
                parent_cells.add(parent)
                assert parent + 32 <= child or child + 64 <= parent
                k = parent + 15
                assert k - 10 == parent + 5 and k + 11 == parent + 26
                assert [2 * k + j - side * pairs for j in range(4)] == list(wall)
                assert 1 <= parent and parent + 31 <= pairs - 2
            windows += 1
        assert len(child_cells) == pairs // 64 - 2
        assert len(parent_cells) == 2 * len(child_cells)
    print("Every translated four-site interval in the 64-site period meets at most one protected set.")
    print(f"Orders 9..18: {windows} triples; target coordinates, margins and multiplicities pass.")


def check_interval_charges(query_drops):
    moves = 0
    births = 0
    crossings = 0
    interior_meetings = 0
    # Put the pre-query global unknown component at [0, length).
    # Clip it against 32- and 64-pair cells in every relative position.
    for length in range(5, 131):
        for q in range(length):
            clean = query_drops(q, length - q - 1)[0] > Fraction(19, 20)
            for look in (-1, 1):
                removed_neighbor = min(length - 1, max(0, q + look))
                gap_low, gap_high = sorted((q, removed_neighbor))
                children = [(0, gap_low), (gap_high + 1, length)]
                long_children = sum(hi - lo >= 5 for lo, hi in children)
                moves += 1
                if long_children == 2:
                    births += 1
                    assert not clean
                if not clean:
                    continue
                assert sum(hi - lo >= 2 for lo, hi in children) <= 1
                for width in (32, 64):
                    for cell in range(1 - width, length):
                        stop = cell + width
                        if min(stop, length) - max(cell, 0) < 5:
                            continue
                        remainders = [
                            (max(cell, lo), min(stop, hi))
                            for lo, hi in children
                            if min(stop, hi) - max(cell, lo) >= 2
                        ]
                        assert len(remainders) == 1
                        lo, hi = remainders[0]
                        if hi - lo > 4:
                            continue
                        crossings += 1
                        # Use the actual protected interior for this cell type.
                        zlo, zhi = (5, 27) if width == 32 else (30, 34)
                        if max(cell + zlo, lo) >= min(cell + zhi, hi):
                            continue
                        assert cell < lo < hi < stop
                        assert (lo, hi) in children
                        assert long_children == 0
                        interior_meetings += 1
    print(f"Global lengths 5..130: {moves} query branches, {births} branches with two long children, all dirty.")
    print(f"Both cell widths/all offsets: {crossings} clean transitions across length 5,")
    print(f"  of which {interior_meetings} meet the protected interior. Every one extinguishes its global long interval.")


def report_constant():
    old = Fraction(6561, 5 * 2**69)
    excess = P**2 / (128 * 3 * 20)
    assert excess == Fraction(3, 41943040)
    print(f"New excess {excess} = {float(excess):.12g}; factor over previous {float(excess / old):,.2f}.")
    print(f"Leading lower bound {float(Fraction(3, 10) + excess):.12f}.")


if __name__ == "__main__":
    seat_c = run_path(str(SEAT_C))
    with redirect_stdout(StringIO()):
        seat_c["verify_potential"]()
        seat_c["verify_zone_submartingale"]()
    print("Seat C's exact potential table and raw-oracle 256 x 2 x 4 local wall check pass.")
    check_geometry()
    check_interval_charges(seat_c["query_drops"])
    report_constant()
