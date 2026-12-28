"""Experiment C. Edit the factorisation of a single circuit, keeping the walk fixed."""
from dataclasses import dataclass, replace
import json

from ground import Hop, Table, film, require, show


@dataclass(frozen=True)
class Circle:
    table: Table
    origin: int
    stops: frozenset[int]

    def __post_init__(self):
        require(self.origin in self.stops and self.stops <= set(self.rows[:-1]), "outside circuit")

    @property
    def rows(self):
        path = self.table.walk(self.origin, len(self.table.last))
        return path[:path.index(self.origin, 1) + 1]

    @property
    def parts(self):
        rows = self.rows
        indices = [i for i, x in enumerate(rows) if x in self.stops]
        return tuple(Hop(rows[i], self.table.spell(rows[i:j+1]), rows[j])
                     for i, j in zip(indices, indices[1:]))

    @property
    def lengths(self):
        return tuple(len(part.word) for part in self.parts)

    def put(self, lengths):
        """Partial lens. Terminal cut at the origin is implicit."""
        rows = self.rows
        lengths = tuple(lengths)
        require(all(type(w) is int and w > 0 for w in lengths)
                and sum(lengths) == len(rows) - 1, "need a partition of one circuit")
        starts = set()
        i = 0
        for w in lengths:
            starts.add(rows[i])
            i += w
        return replace(self, stops=frozenset(starts))

    def change(self, row, retain):
        require(row != self.origin and row in self.rows, "origin or absent row")
        stops = self.stops | {row} if retain else self.stops - {row}
        return replace(self, stops=stops)


def circle(t, x):
    require(x in t.keep, "start at a retained row")
    return Circle(t, x, t.keep.intersection(t.walk(x, len(t.last))))


def score(x=14):
    """Two adjacent factors in the miniature. Erase a boundary, then put it back."""
    t = film()
    before = circle(t, x)
    a, b = before.parts[:2]
    after = before.change(b.start, False)
    joined = after.parts[0]
    require(joined == Hop(x, a.word + b.word, b.end) == t.entry(x, after.stops),
            "edited stop or byte order")
    require(after.put(before.lengths) == before, "lossy edit")
    rows = list(before.rows[:len(joined.word)+1])
    return dict(rows=rows, tokens=list(joined.word), split=len(a.word),
                removed=b.start, before=[a.record(), b.record()], after=joined.record(),
                original_partition=before.lengths, edited_partition=after.lengths)


def render_text(s):
    # Render only the observations of this edit, with explicit modality.
    w = bytes(s["tokens"])
    x, y, z = s["rows"][0], s["removed"], s["rows"][-1]
    k = s["split"]
    return (f"With an entry at {y}, the hop from {x} writes {show(w[:k])}. "
            f"The hop from {y} writes {show(w[k:])} and lands at {z}.\n"
            f"Remove only the stop at {y}. Now the hop from {x} writes {show(w)} "
            f"and lands at {z}. The ordinary walk still visits {y}.")


if __name__ == "__main__":
    print(json.dumps(score(), indent=2))
    print(render_text(score()))
