"""Selective first-return reference; uses the existing sparse band vocabulary."""

import bisect
import importlib.util
import sys
from dataclasses import dataclass
from pathlib import Path

SOURCE = (
    Path(__file__).resolve().parents[1]
    / "permutation-product-probes/sparse-labelled-coordinates/check.py"
)
SPEC = importlib.util.spec_from_file_location("sparse_labelled_reference", SOURCE)
sparse = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = sparse
SPEC.loader.exec_module(sparse)
Band, Domain, Words = sparse.Band, sparse.Domain, sparse.Words


@dataclass
class Counts:
    rounds: int = 0
    intersections: int = 0
    partition_pieces: int = 0
    weighted_steps: int = 0
    peak_live_records: int = 0


def first_return(bands, domain, anchors, words):
    """Return (bands on anchors, counters), appending ordered words to the arena.

    Only interval metadata is inspected. Validation includes all source/image
    coverage and subset checks. A word arena is shared with the input bands.
    """
    sparse.validate(bands, domain, words)
    if anchors.n != domain.n:
        raise ValueError("ambient coordinate mismatch")
    for lo, hi in anchors.intervals:
        i = bisect.bisect_right(domain.starts, lo) - 1
        if i < 0 or hi > domain.intervals[i][1]:
            raise ValueError("anchor interval outside source domain")
    starts = [b.lo for b in bands]
    # Membership toggles at each endpoint, including the outer endpoints.
    boundaries = [x for interval in anchors.intervals for x in interval]
    pending = [Band(lo, hi, 0, 0) for lo, hi in anchors.intervals]
    finished = []
    counts = Counts(peak_live_records=len(pending))
    while pending:
        counts.rounds += 1
        if counts.rounds > domain.m:
            raise AssertionError("validated permutation did not return")
        following = []
        for old in pending:
            cursor, end = old.lo + old.delta, old.hi + old.delta
            j = bisect.bisect_right(starts, cursor) - 1
            while cursor < end:
                base = bands[j]
                stop = min(end, base.hi)
                word = words.concat(old.word, base.word)
                shift = old.delta + base.delta
                counts.intersections += 1
                counts.weighted_steps += stop - cursor
                # Split this translated image at anchor membership boundaries.
                y, y_end = cursor + base.delta, stop + base.delta
                k = bisect.bisect_right(boundaries, y)
                while y < y_end:
                    next_y = min(y_end, boundaries[k]) if k < len(boundaries) else y_end
                    piece = Band(y - shift, next_y - shift, shift, word)
                    (finished if k % 2 else following).append(piece)
                    counts.partition_pieces += 1
                    counts.peak_live_records = max(
                        counts.peak_live_records, len(pending) + len(following) + len(finished)
                    )
                    y = next_y
                    k += 1
                cursor = stop
                j += 1
        pending = following
    finished.sort(key=lambda band: band.lo)
    sparse.validate(finished, anchors, words)
    # Every visited source row belongs to exactly one first-return path.
    assert counts.weighted_steps <= domain.m
    assert counts.intersections <= counts.weighted_steps
    assert len(finished) <= anchors.m
    return finished, counts


def query(bands, starts, row, words):
    """Return original destination and expanded word; expansion is charged work."""
    i = bisect.bisect_right(starts, row) - 1
    if i < 0 or row >= bands[i].hi:
        raise ValueError("query outside anchor set")
    band = bands[i]
    return row + band.delta, words.expand(band.word)
