"""An exact, unoptimised model of mibz2's Open construction, for any thin-run limit.

It follows the shipped constructor's own objects and order of work (`src/open.rs`,
`src/open/endpoint/out_scratch_flat.rs`), with Python lists where the kernel has packed links:

  thin run    a maximal run of equal bytes in the last column, at most LIMIT rows long: retained
  strip       a longer run. The primary row is always retained, so it cuts a strip that holds it
  dock        one slot per retained row, in row order, placed before the n rows. (The source calls
              these positions terminals.) Eliminating every row leaves a map from the dock to itself
  ribbon      one interval of the exchange, moved rigidly. `lands` is where it sits in the last
              column's order, `leaves` where it sits in the first column's order. Reading the text
              forwards, a path leaves by a ribbon in sorted order and lands on a row

The kernel keeps LF's direction (its "top" list is `lands`, its "bottom" list is `leaves`); the
words it joins are already in text order, so nothing here is reversed.
"""

from __future__ import annotations

from dataclasses import dataclass, field

from bz2ref import counts_below, psi_of

LIMIT = 16  # the shipped constant
ATOMS = 256  # the tape starts with the 256 one-byte words, so a literal costs no copy


@dataclass
class Ribbon:
    id: int
    kind: str  # "strip", "from-dock" or "to-dock"
    width: int
    word: bytes
    lands: int | None = None  # first row of its landing side, None when it lands in the dock
    leaves: int | None = None  # first row of its leaving side, None when it leaves the dock


@dataclass
class Step:
    kind: str  # "equal", "cut-out" (the leaving ribbon is wider), "cut-in" (the landing one), "loop"
    into: int  # the ribbon that lands on the last rows
    out: int  # the ribbon that leaves them
    into_width: int
    out_width: int
    rows: int  # how many rows this removes
    into_word: bytes
    out_word: bytes
    joined: bytes
    left: int  # rows still to remove afterwards
    tape: tuple[int, int] | None = None  # (offset, length) appended, if both words had letters


@dataclass
class Open:
    last: bytes
    primary: int
    limit: int
    n: int = 0
    m: int = 0
    psi: list[int] = field(default_factory=list)
    lf: list[int] = field(default_factory=list)
    retained: list[int] = field(default_factory=list)
    strips: list[tuple[int, int, int]] = field(default_factory=list)  # first row, width, byte
    ribbons: list[Ribbon] = field(default_factory=list)
    lands0: list[int] = field(default_factory=list)
    leaves0: list[int] = field(default_factory=list)
    steps: list[Step] = field(default_factory=list)
    lands: list[int] = field(default_factory=list)
    leaves: list[int] = field(default_factory=list)
    width: list[int] = field(default_factory=list)
    word: list[bytes] = field(default_factory=list)
    tape: bytearray = field(default_factory=bytearray)
    puts: int = 0


def runs(last: bytes):
    i, n = 0, len(last)
    while i < n:
        j = i + 1
        while j < n and last[j] == last[i]:
            j += 1
        yield i, j - i, last[i]
        i = j


def build(last: bytes, primary: int, limit: int = LIMIT) -> Open:
    o = Open(last, primary, limit, n=len(last))
    n = o.n
    o.psi = psi_of(last)
    o.lf = [0] * n
    for f, row in enumerate(o.psi):
        o.lf[row] = f
    x = 0
    for row, w, c in runs(last):
        if w <= limit:
            o.retained += range(row, row + w)
            continue
        if row <= primary < row + w:
            o.retained.append(primary)
            cut = [(row, primary - row, c), (primary + 1, row + w - primary - 1, c)]
        else:
            cut = [(row, w, c)]
        o.strips += [s for s in cut if s[1]]
    o.retained.sort()
    o.m = len(o.retained)
    assert o.m + sum(w for _, w, _ in o.strips) == n

    def ribbon(kind, width, word=b"", lands=None, leaves=None):
        o.ribbons.append(Ribbon(len(o.ribbons), kind, width, word, lands, leaves))
        return len(o.ribbons) - 1

    for row, w, c in o.strips:
        ribbon("strip", w, bytes([c]), row, o.lf[row])
    # The last column's order: strips, and between them the retained rows, which come from the dock
    from_dock, land = [], []
    x = 0
    for i, (row, w, _) in enumerate(o.strips):
        if x < row:
            from_dock.append(ribbon("from-dock", row - x, lands=x))
            land.append(from_dock[-1])
        land.append(i)
        x = row + w
    if x < n:
        from_dock.append(ribbon("from-dock", n - x, lands=x))
        land.append(from_dock[-1])
    # The first column's order: the strips' images, and between them the rows that go to the dock
    to_dock, leave = [], []
    x = 0
    for i in sorted(range(len(o.strips)), key=lambda i: o.lf[o.strips[i][0]]):
        at, w = o.lf[o.strips[i][0]], o.strips[i][1]
        if x < at:
            to_dock.append(ribbon("to-dock", at - x, leaves=x))
            leave.append(to_dock[-1])
        leave.append(i)
        x = at + w
    if x < n:
        to_dock.append(ribbon("to-dock", n - x, leaves=x))
        leave.append(to_dock[-1])
    o.lands0, o.leaves0 = to_dock + land, from_dock + leave
    o.width = [r.width for r in o.ribbons]
    o.word = [r.word for r in o.ribbons]
    return o


def induce(o: Open) -> Open:
    """Remove the last rows, one splice at a time, until only the dock is left."""
    land, leave = list(o.lands0), list(o.leaves0)
    W, word, left = o.width, o.word, o.n
    while left:
        x, y = land[-1], leave[-1]  # x lands on the last rows; y leaves them
        a, b = W[x], W[y]
        w = min(a, b)
        left -= w
        if x == y:
            o.steps.append(Step("loop", x, y, a, b, w, word[x], word[y], b"", left))
            land.pop()
            leave.pop()
            continue
        s = Step("", x, y, a, b, w, word[x], word[y], word[x] + word[y], left)
        if s.into_word and s.out_word:
            s.tape = (ATOMS + len(o.tape), len(s.joined))
            o.tape += s.joined
            o.puts += 1
        if a <= b:  # all of x goes on through y; y keeps what is left of it
            land.pop()
            land.insert(land.index(y) + 1, x)
            word[x] = s.joined
            if a == b:
                s.kind = "equal"
                land.remove(y)
                leave.pop()
            else:
                s.kind = "cut-out"
                W[y] = b - w
        else:  # only the last part of x goes on, and it is all of y
            s.kind = "cut-in"
            leave.pop()
            leave.insert(leave.index(x) + 1, y)
            word[y] = s.joined
            W[x] = a - w
        o.steps.append(s)
    o.lands, o.leaves = land, leave
    return o


@dataclass
class Band:
    at: int  # first position in arrival order (sorted by the final letter, then by row)
    width: int
    source: int  # the first retained rank that leaves with this word
    letter: int  # the retained row's own letter, which ends the word
    word: bytes


def seal(o: Open) -> list[Band]:
    """Cut the last map at ribbon edges and at letters: one word per band, one band for many rows."""
    source, x = {}, 0
    for q in o.leaves:
        source[q] = x
        x += o.width[q]
    assert x == o.m
    per = [0] * 256
    for row in o.retained:
        per[o.last[row]] += 1
    bands, it, inside, k = [], 0, 0, 0
    for a in range(256):
        end = k + per[a]
        while k < end:
            q = o.lands[it]
            w = min(end - k, o.width[q] - inside)
            bands.append(Band(k, w, source[q] + inside, a, o.word[q] + bytes([a])))
            k += w
            inside += w
            if inside == o.width[q]:
                it, inside = it + 1, 0
    return bands


def wire(o: Open, bands: list[Band]) -> list[tuple[int, int]]:
    """links[rank] = (the next retained rank going forwards in the text, band)"""
    queue: dict[int, list[int]] = {}
    for rank, row in enumerate(o.retained):
        queue.setdefault(o.last[row], []).append(rank)
    links: list = [None] * o.m
    used = dict.fromkeys(queue, 0)
    for i, b in enumerate(bands):
        for j in range(b.width):
            links[b.source + j] = (queue[b.letter][used[b.letter] + j], i)
        used[b.letter] += b.width
    assert None not in links
    return links


def tour(o: Open, links: list[tuple[int, int]]) -> list[tuple[int, int]]:
    """(rank, band) hop by hop, from the primary row until it comes round again."""
    start = rank = o.retained.index(o.primary)
    hops = []
    while True:
        to, band = links[rank]
        hops.append((rank, band))
        rank = to
        if rank == start:
            return hops


def spell(o: Open, bands: list[Band], hops: list[tuple[int, int]]) -> bytes:
    once = b"".join(bands[b].word for _, b in hops)
    assert o.n % len(once) == 0
    return once * (o.n // len(once))


def direct_first_return(o: Open, row: int) -> tuple[int, bytes]:
    """The definition, with no induction: walk row by row until the next retained row."""
    kept = set(o.retained)
    out = bytearray()
    while True:
        row = o.psi[row]
        out.append(o.last[row])
        if row in kept:
            return row, bytes(out)


def bucket_starts(last: bytes) -> list[int]:
    return counts_below(last)
