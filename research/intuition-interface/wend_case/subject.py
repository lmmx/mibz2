"""A finite semantics over two ordinary strings. No Wend or solver dependency."""
from dataclasses import dataclass
from itertools import product
import json
from pathlib import Path

PIN = "b3bd497547e6e45abb168e8bdfe89232f958cd32"
HERE = Path(__file__).resolve().parent
FORMS = ("cross", "aligned", "copy")
LINKS = ("fresh", "reuse", "renamed")
CELLS = tuple(product(range(2), repeat=2))
ALL = frozenset(CELLS)
DIAGONAL = frozenset((i, i) for i in range(2))


@dataclass(frozen=True)
class Question:
    form: str = "cross"
    link: str = "fresh"
    shared: bool = True

    def __post_init__(self):
        if (self.form not in (*FORMS, "short", "mirror") or self.link not in LINKS
                or type(self.shared) is not bool):
            raise ValueError("outside the two-slot experiment")

    @property
    def key(self):
        return f"{self.form}/{self.link}/{'shared' if self.shared else 'independent'}"

    @property
    def values(self):
        return ("a", "b") if self.form == "short" else ("red", "blue")

    @property
    def right(self):
        return "y" if self.link == "renamed" else "x"

    @property
    def inventories(self):
        first, last = self.values
        if self.form == "mirror":
            first, last = last, first
        left = tuple(x + "-" + first for x in self.values)
        if self.form == "copy":
            return left, left
        fixed = first if self.form == "aligned" else last
        return left, tuple(fixed + "-" + x for x in self.values)

    @property
    def legal(self):
        return DIAGONAL if self.shared and self.right == "x" else ALL

    @property
    def equal(self):
        left, right = self.inventories
        return frozenset((i, j) for i, j in CELLS if left[i] == right[j])

    @property
    def hits(self):
        return self.legal & self.equal


POOL = tuple(Question(*args) for args in product(FORMS, LINKS, (True, False)))
MIRRORS = tuple(Question("mirror", k, s) for k in LINKS for s in (True, False))
PROBES = tuple(Question("short", "fresh", s) for s in (True, False))


def reading():
    data = json.loads((HERE / "wend.json").read_text(encoding="utf-8"))
    if data["commit"] != PIN:
        raise ValueError("unrecognised Wend revision")
    return data["observations"]
