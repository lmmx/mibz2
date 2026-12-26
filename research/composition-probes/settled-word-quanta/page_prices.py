"""F22. Price ways to preserve output and action bounds between adjacent runs."""

from __future__ import annotations

import csv
import io
import json
from dataclasses import dataclass, field

from page_bounds import ROOT, SIZES
from prices import ANCHOR, SHAPES, X1, Ledger, wall

SAVE = ROOT / "f22"
FACTOR = 0.85
PRED = 0.60


@dataclass(frozen=True)
class Bill:
    label: str
    old: dict = field(default_factory=dict)
    new: dict = field(default_factory=dict)
    bytes: dict = field(default_factory=dict)
    cycles: dict = field(default_factory=dict)
    changes: int = 0
    risk: str = ""

    def __add__(self, other):
        def combine(a, b):
            assert not a.keys() & b.keys()
            return {**a, **b}

        return Bill(
            self.label + " + " + other.label,
            combine(self.old, other.old),
            combine(self.new, other.new),
            combine(self.bytes, other.bytes),
            combine(self.cycles, other.cycles),
            self.changes + other.changes,
            self.risk + " " + other.risk,
        )


def records(split):
    return tuple(
        json.loads((ROOT / f"f21/{prefix}{split}.json").read_bytes())
        for prefix in ("", "strict-", "mix-")
    )


def alternatives(split):
    bounds, full, freq = records(split)
    old = bounds["old"]
    agg = freq["agg"]
    strict = full["strict"]
    base = bounds["windows"]["64"]
    pages = old["pages"]
    starts = base["launched"]
    reused = base["reused"]
    views = old["views"]
    groups = old["groups"]
    exits = old["head_read"]
    actions = old["group_actions"]
    visits = old["short_visits"] + old["long_visits"]
    guard = agg["head/guard"] + agg["extend/guard"]
    assert exits == base["exits"]
    assert groups == base["groups"] and starts + reused == views
    assert actions == base["actions"] and exits >= actions
    offers = {}

    def add(key, bill, family="other", w=64):
        assert key not in offers
        offers[key] = (bill, family, w)

    def stay(w, biased=False):
        window = bounds["windows"][str(w)]
        a = window["launched"]
        r = window["reused"]
        e = window.get("lost_exits", 0)
        n = window.get("lost_actions", 0)
        q = window["restarts"]
        old = {"clamp and address": 6 * r}
        new = {
            "reuse entry": 4 * a,
            "relative position": exits - e,
            "mark origin": 2 * a if biased else actions - n,
            "exhausted proof": 8 * (guard + q),
            "window mask": 0
            if w == 64
            else (groups + exits - e - window.get("lost_groups", 0) + 2) // 3,
            "ineligible page": 6 * window.get("fallback", 0),
        }
        detail = "Absolute mark offset." if not biased else "Wrap only the proven u32 mark bias."
        # When the view does not fit the block or guard, retain the
        # original page implementation. A call is charged per lost page.
        return Bill(
            f"Retain {w} KiB view" + (" with CRC bias" if biased else ""),
            old,
            new,
            cycles={"index pressure": a},
            changes=2 * q,
            risk=detail + " Re-borrow on crossing. Keep the exact suffix.",
        )

    def whole(w):
        z = strict[str(w)]
        a = z["probed"]
        # Avoid two instructions on each fast repeated guard. A distinct
        # loop body and its alignment can cost even when coverage is high.
        return Bill(
            "whole remaining output guard",
            {"following guard": 2 * z["critical"]},
            {"dispatch and product": 6 * a, "extra loop": 2 * z["admit"]},
            cycles={"body placement": 2 * a},
            changes=z["transitions"],
            risk="The worst-case product must preserve the old suffix too.",
        )

    local = Bill(
        "defer used count",
        {"external count": 4 * actions},
        {"enter and commit": 4 * pages, "live cursor": actions},
        risk="Copy back even before an exact suffix. No credit for eliminating the insertion check.",
    )
    tranche = Bill(
        "bound 256 action slots",
        {"external count": 4 * actions, "mark limit": 2 * actions},
        {"span setup and commit": 10 * pages, "byte index": actions, "cursor spill": actions},
        risk="Check remaining space once. The final count can reach 256.",
    )
    narrow = Bill(
        "store page-local byte count",
        {"external count": 4 * actions},
        {"handoff": 6 * pages, "byte conversion": 2 * actions},
        risk="Carry both the base cursor and a wider final count.",
    )
    marked = full["observed"]["marked_pages"]
    touched = Bill(
        "commit cursor only on dirty pages",
        {"external count": 4 * actions},
        {"load and test": 4 * pages, "return": 2 * marked, "live count": actions},
        changes=2 * min(marked, pages - marked),
        risk="Upper bound on dirty-page transitions.",
    )
    pack = Bill(
        "pack length and code at insert",
        {"one fewer store": actions},
        {"shift and union": 2 * actions},
        risk="The two source fields are live in different registers.",
    )
    pair = Bill(
        "prepare one code and length pair per head",
        {"one fewer store": actions},
        {"pair preparation": 3 * old["made_heads"], "use low half": exits},
        {"extra record bytes": 2 * (old["made_heads"] + exits)},
        risk="Every small head must still recover its exact length.",
    )
    suffix = Bill(
        "carry continuation source in head",
        {"reload extent": 4 * actions},
        {"prepare source": 2 * old["made_heads"], "multiply stride": exits},
        {"longer front": 4 * (exits + old["made_heads"])},
        risk="Keep old descriptor and CRC seed.",
    )
    residue = Bill(
        "record terminal offset",
        {"mark distance": actions},
        {"rebuild start": 2 * actions, "initial state": 2 * pages},
        risk="Next start is still an input of CRC.",
    )
    pointer = Bill(
        "advance a mark slice",
        {"external count": 4 * actions},
        {"reslice": 3 * actions, "measure count": 5 * pages},
        risk="Retain the exact remaining capacity.",
    )
    continuation = Bill(
        "narrow continuation end",
        {"extension limits": 4 * actions},
        {"end bias and ordering": 4 * actions},
        risk="The end, unlike the start, can be past 65,535.",
    )
    blocks = Bill(
        "limit variable tail by lines",
        {"extension limits": 4 * actions},
        {"word shifts and setup": 5 * actions, "per line": old["continuation64"]},
        risk="Source and destination can have different alignment.",
    )
    page_max = Bill(
        "compute maximum occupied extent per page",
        {"clamp and address": 6 * reused, "subsequent guard": 2 * reused},
        {"second walk": 3 * visits, "enter page": 4 * pages},
        {"reread tape": 2 * visits},
        risk="Cost the extra pass. No eligibility credit.",
    )
    scan = Bill(
        "pass actual page lengths during construction",
        page_max.old,
        {"width and sum": 2 * visits, "per page": 6 * pages},
        {"page lengths": 8 * pages},
        risk="No edits to the chase in this screen. Even a two-slot sum costs more than the saving.",
    )
    lazy = Bill(
        "retest coverage at each long",
        {"subsequent guard": 2 * strict["64"]["possible"]},
        {"new bound": 4 * exits},
        risk="A later proof is paid by many earlier misses.",
    )
    plain = Bill(
        "bias the mark without retaining a view",
        {"tile pointer": 2 * actions},
        {"precompute bias": 2 * views, "add bias": actions},
        risk="A new bias after every long.",
    )
    headonly = Bill(
        "stay until first extension",
        {"reuse until marked": 6 * (reused - base["continuation_same"])},
        {
            "entry and leave": 4 * (starts + actions),
            "relative position": exits,
            "release": 2 * actions,
        },
        risk="Do not assume the continuation runs inside the same borrow.",
    )
    after = Bill(
        "stay after extensions only",
        {"reuse after mark": 6 * base["continuation_same"]},
        {"entry": 4 * (views - base["continuation_same"]), "relative": actions},
        risk="Deferring only the slow exit incurs setup too often.",
    )

    for w in SIZES:
        add("W" + str(w), stay(w), "basic", w)
        add("B" + str(w), stay(w, True), "bias", w)
        add("H" + str(w), stay(w, True) + whole(w), "whole", w)
    for k, item in (
        ("local", local),
        ("slots", tranche),
        ("narrow", narrow),
        ("dirty", touched),
        ("pack", pack),
        ("pair", pair),
        ("front", suffix),
        ("end", residue),
        ("slice", pointer),
        ("lines", blocks),
        ("maximum", page_max),
        ("sum", scan),
        ("retry", lazy),
        ("mark", plain),
        ("until", headonly),
        ("after", after),
    ):
        add(k, item)
    for k, item, family in (
        ("L", local, "cursor"),
        ("T", tranche, "span"),
        ("N", narrow, "cursor"),
        ("D", touched, "cursor"),
        ("A", pointer, "cursor"),
        ("E", continuation, "end"),
    ):
        add(k + "64", stay(64) + item, family)
        add(k + "B64", stay(64, True) + item, family)
    for w in (256, 512):
        add(f"LH{w}", stay(w, True) + whole(w) + local, "whole", w)
        add(f"TH{w}", stay(w, True) + whole(w) + tranche, "whole", w)
    assert len(offers) == 50
    return offers


def rates(split):
    refs = json.loads((ROOT / f"f18/control-{split}.json").read_bytes())
    offers = alternatives(split)
    cells = {}
    for layout, control in refs.items():
        prev = control["cells"]["Offset"]
        ledger = Ledger(control["output"], layout)
        scale = X1 / ledger.output / 1e6
        z = ledger.rates
        u = z["issue"]
        for key, (bill, family, w) in offers.items():
            old = {k: u * v for k, v in bill.old.items()}
            retire = {k: FACTOR * v for k, v in old.items()}
            costs = {k: u * v for k, v in bill.new.items()}
            costs.update({k: z["hot"] * v for k, v in bill.bytes.items()})
            costs.update({k: z["clk"] * v for k, v in bill.cycles.items()})
            assert len(costs) == len(bill.new) + len(bill.bytes) + len(bill.cycles)
            costs["outcome changes"] = PRED * bill.changes * z["miss"]
            ledger.price(key, bill.label, old, retire, costs, family, bill.risk.strip())
            row = ledger.entries[key]
            removed = prev["removed"] + row["cost"]["removed"]
            added = prev["added"] + row["cost"]["added"]
            total = ANCHOR - wall(removed, added)
            delta = total - prev["now"]
            assert delta <= row["free_ms"] + 1e-9
            strict = (
                ANCHOR
                - wall(removed, added + (1 - PRED) * bill.changes * z["miss"] * scale)
                - prev["now"]
            )
            row.update(
                family=family,
                width=w,
                control=prev["now"],
                total=total,
                delta=delta,
                high=strict,
                combined=dict(removed=removed, added=added),
                stress=ANCHOR - wall(0.9 * removed, 1.25 * added),
                raw=dict(
                    removed=bill.old,
                    added=bill.new,
                    bytes=bill.bytes,
                    cycles=bill.cycles,
                    shifts=bill.changes,
                    ops=sum(bill.old.values()) - sum(bill.new.values()),
                ),
            )
        cells[layout] = ledger.entries
    assert set(cells) == set(SHAPES)
    return cells


def rank(cells):
    def merit(k):
        return min(cells[l][k]["delta"] for l in SHAPES)

    keys = sorted(cells["D"], key=lambda k: (-merit(k), k))
    accepted = [k for k in keys if merit(k) > 0 and min(cells[l][k]["total"] for l in SHAPES) > 0]

    def take(families):
        return next((k for k in accepted if cells["D"][k]["family"] in families), None)

    chosen = [take(("basic",)), take(("cursor",)), take(("whole", "span", "end"))]
    assert chosen[0] == "W64" and len(set(chosen)) == 3 and None not in chosen
    return keys, chosen


def report(cells, keys, chosen):
    stream = io.StringIO()
    t = csv.writer(stream, delimiter="\t", lineterminator="\n")
    t.writerow(
        [
            "id",
            "design",
            "free x4 ms",
            "cost x1 cpu ms",
            "D delta",
            "J delta",
            "D total",
            "J total",
            "J high misses",
            "lower stress",
            "choice",
        ]
    )
    for k in keys:
        d, j = [cells[l][k] for l in "DJ"]
        t.writerow(
            [
                k,
                d["name"],
                f"{d['free_ms']:.6f}",
                f"{d['cost']['added']:.6f}",
                *(
                    f"{v:+.6f}"
                    for v in (
                        d["delta"],
                        j["delta"],
                        d["total"],
                        j["total"],
                        j["high"],
                        min(d["stress"], j["stress"]),
                    )
                ),
                "build" if k in chosen else "priced",
            ]
        )
    return stream.getvalue()


if __name__ == "__main__":
    c = rates("train")
    keys, picks = rank(c)
    SAVE.mkdir(exist_ok=True)
    (SAVE / "prices.json").write_text(json.dumps(c, sort_keys=True, indent=1) + "\n")
    (SAVE / "rank.tsv").write_text(report(c, keys, picks))
    (SAVE / "choice.json").write_text(json.dumps(picks) + "\n")
    print(picks)
