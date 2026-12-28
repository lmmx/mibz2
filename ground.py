"""Small finite subject shared by the experiments. Coordinates are original rows."""
from dataclasses import dataclass
from itertools import groupby
import bz2
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent


def require(test, why):
    if not test:
        raise ValueError(why)


@dataclass(frozen=True)
class Hop:
    start: int
    word: bytes
    end: int

    def record(self):
        return dict(start=self.start, word=list(self.word), end=self.end)


@dataclass(frozen=True)
class Table:
    last: bytes
    primary: int
    limit: int

    def __post_init__(self):
        require(0 <= self.primary < len(self.last) and self.limit >= 0, "invalid table")

    @property
    def psi(self):
        # A stable argsort maps a row of F to the same occurrence in L.
        return tuple(sorted(range(len(self.last)), key=self.last.__getitem__))

    @property
    def keep(self):
        out = {self.primary}
        i = 0
        for _, group in groupby(self.last):
            j = i + len(list(group))
            if j - i <= self.limit:
                out.update(range(i, j))
            i = j
        return frozenset(out)

    def walk(self, x, n):
        """n departures and one extra row for the landing."""
        psi = self.psi
        require(0 <= x < len(psi) and n >= 0, "invalid walk")
        rows = [x]
        for _ in range(n):
            rows.append(psi[rows[-1]])
        return tuple(rows)

    def spell(self, path):
        # Label of x -> y is L[y] = F[x]. No byte is emitted on arrival alone.
        return bytes(self.last[y] for y in path[1:])

    def path(self, x, stops=None):
        stops = self.keep if stops is None else stops
        require(x in stops and set(stops) <= set(range(len(self.last))), "invalid stops")
        rows = self.walk(x, len(self.last))
        j = next(i for i in range(1, len(rows)) if rows[i] in stops)
        return rows[:j + 1]

    def entry(self, x, stops=None):
        p = self.path(x, stops)
        return Hop(x, self.spell(p), p[-1])


def backwards(table):
    """Independent LF computation, following src/open/checks.rs::audit."""
    counts = [0] * 256
    for c in table.last:
        counts[c] += 1
    offset = [0]
    for count in counts:
        offset.append(offset[-1] + count)
    lf = []
    for c in table.last:
        lf.append(offset[c])
        offset[c] += 1
    result = {}
    keep = table.keep
    for end in sorted(keep):
        y = end
        letters = bytearray()
        while True:
            letters.append(table.last[y])
            y = lf[y]
            if y in keep:
                break
        result[y] = Hop(y, bytes(reversed(letters)), end)
    return result


def film(name="mini"):
    require(name in ("mini", "loop"), "unknown film example")
    d = json.loads((ROOT / "evidence" / (name + ".json")).read_text())
    exchange = d["open"]
    t = Table(bytes(d["last"]), d["primary"], exchange["limit"])
    ranks = sorted(t.keep)
    require(ranks == exchange["retained"], "wrong retained rows")
    require(list(t.psi) == d["psi"], "wrong direction or occurrence")
    path = t.walk(t.primary, len(t.last))
    require(list(path[:-1]) == d["walk"] and list(t.spell(path)) == d["block"], "walk")
    require(bz2.decompress(bytes.fromhex(d["stream"])) == d["text"].encode(), "stream")
    require(len(exchange["links"]) == len(ranks), "incomplete table")
    reverse = backwards(t)
    for x, (target, band) in zip(ranks, exchange["links"]):
        recorded = Hop(x, bytes(exchange["bands"][band]["word"]), ranks[target])
        require(t.entry(x) == recorded == reverse[x], f"disagreement at row {x}")
    return t


def show(word):
    if word == b",":
        return "a comma"
    if word == b"!":
        return "an exclamation mark"
    if word == b" ":
        return "a space"
    if word == bytes([2]):
        return "the count byte 0x02"
    if word.endswith(b" ") and not word.endswith(b"  "):
        return show(word[:-1]) + " followed by a space"
    if all(33 <= c < 127 or c == 32 for c in word) and not word.startswith(b" "):
        return "“" + word.decode("ascii") + "”"
    return repr(word)
