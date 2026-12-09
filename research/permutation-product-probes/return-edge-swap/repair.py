"""Conditional two-successor edit on certified labelled first-return records.

The operation never traverses a permutation or expands an emitted word. Location
witness semantics and old cycle coverage are caller preconditions, not claims
established by the cheap local shape checks below.
"""
from dataclasses import dataclass


@dataclass(frozen=True, eq=False)
class Word:
    steps: int
    atom: bytes | None = None
    left: 'Word | None' = None
    right: 'Word | None' = None


def run(atom, steps):
    if not isinstance(atom, bytes) or type(steps) is not int or steps < 0:
        raise ValueError('a run needs bytes and a nonnegative integer step count')
    return Word(steps, atom)


EMPTY = run(b'', 0)


def cat(left, right):
    if left.steps == 0:
        return right
    if right.steps == 0:
        return left
    return Word(left.steps + right.steps, left=left, right=right)


def split(word, count):
    """Split by original edges, using O(height) visits and new concat records."""
    if type(count) is not int or not 0 <= count <= word.steps:
        raise ValueError('cut outside word step range')
    before, after = [], []
    while word.atom is None:
        if count < word.left.steps:
            after.append(word.right)
            word = word.left
        else:
            before.append(word.left)
            count -= word.left.steps
            word = word.right
    left, right = run(word.atom, count), run(word.atom, word.steps - count)
    for prefix in reversed(before):
        left = cat(prefix, left)
    for suffix in reversed(after):
        right = cat(right, suffix)
    return left, right


@dataclass(frozen=True)
class Record:
    source: int
    target: int
    word: Word


@dataclass(frozen=True)
class Location:
    anchor: int
    offset: int
    row: int
    successor: int


def local_check(records, loc):
    if any(type(x) is not int or x < 0 for x in (
        loc.anchor, loc.offset, loc.row, loc.successor
    )):
        raise ValueError('location fields must be nonnegative integer coordinates')
    if loc.anchor not in records:
        raise ValueError('location anchor has no supplied record')
    rec = records[loc.anchor]
    if rec.source != loc.anchor or rec.word.steps <= 0:
        raise ValueError('invalid return-record header')
    if not loc.offset < rec.word.steps:
        raise ValueError('location offset outside return record')
    if (loc.offset == 0) != (loc.row == loc.anchor):
        raise ValueError('only the first source row is the anchor')
    if loc.offset == rec.word.steps - 1 and loc.successor != rec.target:
        raise ValueError('last edge must end at record target')
    return rec


def repair(records, x, y):
    """Return (at most two changed records, optional detached-cycle record).

    Requires a genuine permutation, old anchors meeting every old cycle, exact
    records and true Location witnesses. Local checks cannot certify these.
    Detached.source is the sole additional anchor needed to restore coverage.
    """
    a, b = local_check(records, x), local_check(records, y)
    if x.row == y.row:
        raise ValueError('the two edited rows must differ')
    if x.anchor != y.anchor:
        xp, xs = split(a.word, x.offset + 1)
        yp, ys = split(b.word, y.offset + 1)
        return {
            a.source: Record(a.source, b.target, cat(xp, ys)),
            b.source: Record(b.source, a.target, cat(yp, xs)),
        }, None
    if x.offset == y.offset:
        raise ValueError('distinct rows cannot occupy the same path position')
    if x.offset > y.offset:
        x, y = y, x
    prefix, rest = split(a.word, x.offset + 1)
    middle, suffix = split(rest, y.offset - x.offset)
    if x.successor in records:
        raise ValueError('detached interval must start outside old anchors')
    return {
        a.source: Record(a.source, a.target, cat(prefix, suffix)),
    }, Record(x.successor, x.successor, middle)
