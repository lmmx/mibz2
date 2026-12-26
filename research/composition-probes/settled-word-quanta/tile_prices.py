"""F19. Price changes to the completed-tile proof before generating any decoder."""

from __future__ import annotations

import csv
import io
import json
from dataclasses import dataclass, field

from prices import ANCHOR, SHAPES, X1, Ledger, wall
from tile_geometry import ROOT

SAVE = ROOT / "f19"
FRACTION = 0.85
CENTRAL = 0.60
HIGH = 1.00
CARRY = "carry"
COMPACT = "compact"
LOCAL = "ordinary"


@dataclass
class Counts:
    """Raw counts, priced just once. Remove slots and charge every addition."""

    retired: dict = field(default_factory=dict)
    new: dict = field(default_factory=dict)
    bytes_in: dict = field(default_factory=dict)
    serial: dict = field(default_factory=dict)
    shifts: int = 0

    def combine(self, other):
        both = Counts()
        for key in ("retired", "new", "bytes_in", "serial"):
            a, b = getattr(self, key), getattr(other, key)
            assert not a.keys() & b.keys()
            setattr(both, key, {**a, **b})
        both.shifts = self.shifts + other.shifts
        return both


def designs(x):
    a = x["actions"]
    t = x["marked"]
    g = x["post_groups"]
    b = x["programs"]
    n = a - t
    assert x["regular"] == x["initial_groups"] + g
    candidates = {}

    def put(i, desc, bill, note, finish=LOCAL, ok=True):
        assert i not in candidates
        candidates[i] = (desc, bill, note, finish, ok)

    # Remove at most the increment, terminal conditional, running tile
    # length copy and spilled start pointer, after retaining the next load.
    end = Counts({"lookahead state": 5 * n}, {"close sentinel": 6 * t}, {"sentinel": 8 * t})
    key = Counts({"factor bounds": 2 * a}, {"mask power minus 128": a})

    # Two checked ranges. Each currently has a subtraction, two tests
    # and two conditional branches or equivalent. Retain gap arithmetic.
    def view(w, loop=False, direct=False):
        z = f"bound_{w}_"
        k = x[z + ("direct" if direct else "marks")]
        m = x[z + "groups"] - x["initial_groups"] if k == a else g
        # One full new safe range check if we still pass a variable slice.
        # A wrapping u16 index instead has a cost on each regular load.
        bill = Counts(
            {"window checks": 10 * k},
            {
                "prove outer window": (11 if direct else 16) * t,
                "new indexes": (3 if loop else 5) * k,
                "regular wrap": int(loop) * m,
            },
            {},
            {"slower dispatch": 4 * t + 6 * (a - k)},
        )
        return bill, k * 10 >= 9 * a

    unrestricted, _ = view(65535)
    tight, _ = view(65535, loop=True)
    front, frontok = view(65535, direct=True)
    power = "The maximum n plus r is 16,447. Mask n plus r minus 128 to 14 bits and use the shifted factor base."
    put(
        "01",
        "Append one end mark and visit adjacent pairs",
        end,
        "Reserve an extra mark, including a completely full last page.",
    )
    put(
        "02",
        "Peel the final mark into a second copy",
        Counts(
            {"last mark test": 4 * n}, {"enter and rejoin": 14 * t, "duplicate loop burden": 2 * a}
        ),
        "The last gap still needs the same arithmetic.",
    )
    put("03", "Bound the power with its known offset", key, power)
    put(
        "04",
        "Guard a 2,048-entry factor view per tile",
        Counts(
            {"lookup test": 2 * x["power_2047_tile"]}, {"upper bound and aggregate": 3 * a + 9 * t}
        ),
        "Finding the bad mark is part of the work. Keep the full lookup available.",
    )
    put(
        "05",
        "Store length minus 128 in the existing action",
        Counts({"checked key and offset": 3 * a}, {"shorten action": 2 * a, "rebias from": a}),
        "The constructor and consumer must agree even on exact tails.",
    )
    put(
        "06",
        "Write end instead of start",
        Counts({"recreate end": a}, {"recreate next start": 2 * n, "form end": a}),
        "The next word length becomes an input to the current step.",
    )
    put(
        "07",
        "Move the seed into a wider action",
        Counts(
            {"index, range and pointer": 5 * a},
            {"slot read and write": 6 * a},
            {"wider marks": 16 * a},
        ),
        "Seed work moves to spelling. Charge both sides of the larger record.",
    )
    put(
        "08",
        "Store the preceding gap at insertion",
        Counts(
            {"gap difference and end": 3 * a},
            {"retain and update stop": 4 * a, "last gap": 4 * t},
            {"gap field": 4 * a},
        ),
        "The first mark of each tile needs special handling.",
    )
    put(
        "09",
        "Shift the factor check to a tile guard",
        Counts({"lookup test": 2 * a}, {"per-mark length maximum": 2 * a, "precheck": 5 * t}),
        "A bound already exists. Transporting it still has a cost.",
    )
    put(
        "10",
        "Make one sub-slice for the word and following gap",
        Counts({"two ranges": 10 * a}, {"slice and split bounds": 9 * a}),
        "A variable sub-slice still has to include the marked word end.",
    )
    put(
        "11",
        "Fixed window beginning at the tile",
        front,
        "Leave the final short supply on the existing exact path.",
        ok=frontok,
    )
    put(
        "12",
        "Rebase the full window once per tile",
        unrestricted,
        "The starts of both boundary loads are u16. Retain the start/end ordering check.",
    )
    put(
        "13",
        "Rebase with a narrow looping index",
        tight,
        "Trade the last range check for one narrow instruction per ordinary load.",
    )
    for i, w in enumerate((32768, 40960, 49152, 57344), 14):
        v, ok = view(w)
        # Non-power-of-two upper bounds lose the wrapping-index proof.
        v.new["smaller bound"] = 2 * x[f"bound_{w}_marks"]
        put(
            f"{i:02}",
            f"Rebase only through {w:,} bytes",
            v,
            "Two new endpoint guards remain. The old loop covers a miss.",
            ok=ok,
        )
    put(
        "18",
        "Double the action bank for a fixed input size",
        Counts(
            {"advance cursor bounds": 3 * a},
            {"bank index and stop": 3 * a + 6 * t},
            {"separate initial storage": 4096 * b},
        ),
        "Unused slots need safe initialization.",
    )
    put(
        "19",
        "Replace the prefix copy with a masked backward load",
        Counts(
            {"retired prefix call": 20 * x["prefix_frame"]},
            {"guard and extra shuffle": 9 * t},
            {"mask and duplicated bytes": 64 * x["prefix_frame"] + x["prefix_masked"]},
            {"cold start miss": 8 * b},
        ),
        "One ineligible first tile still pays the original copy.",
    )
    put(
        "20",
        "Select the power and next start while spelling",
        Counts(
            {"next and power address": 8 * a},
            {"previous mark, finish power and gap": 11 * a, "finalize": 8 * t},
            {"previous mark traffic": 12 * a},
        ),
        "The omitted word cannot know the next edited start in advance.",
    )
    put(
        "21",
        "Split the SEAM mask into sixteen byte lanes",
        Counts({"full masks replaced": 4 * a}, {"lane index and broadcast": 6 * a}),
        "A smaller mask table does not remove an operand.",
    )
    # A full hardware step has 24 data instructions. A nonempty
    # leading interval can fuse with the next group by advancing the
    # inactive lanes one more group without an intermediate data XOR.
    for i, k in enumerate((0, 16, 32, 48), 22):
        if k:
            hits = x[f"merge_{k}_hits"]
            toggles = x[f"merge_{k}_transitions"]
            last = x[f"merge_{k}_last_group"]
        else:
            hits = x["zero_merge"]
            toggles = x["zero_changes"]
            last = 0
        put(
            str(i),
            f"Merge a {k}-byte seam limit into the next full step",
            Counts(
                {"inactive lanes": (24 - 6 * (k // 16)) * hits},
                {
                    "test gap and size": 4 * a,
                    "second power and shuffle": (4 + 4 * int(k > 0)) * hits,
                    "changed loop edge": 2 * last,
                },
                shifts=toggles,
            ),
            "Defer untouched lanes by another 64 bytes. Zero is a separate form.",
        )
    for i, k in enumerate((2, 4, 8), 26):
        q = x[f"chunks_{k}_unrolled"]
        rest = x[f"chunks_{k}_residual"]
        hits = x[f"chunks_{k}_spans"]
        put(
            str(i),
            f"Unroll the following loop by {k}",
            Counts(
                {"control and repeat key": 4 * q * (k - 1)},
                {"dispatch": 4 * a, "two loops": 4 * hits + rest},
                shifts=x[f"chunks_{k}_changes"],
            ),
            "Each short interval enters the residue path. No throughput multiplier.",
        )
    put(
        "29",
        "Keep the regular power pair in a register",
        Counts(
            {"reload low half": g},
            {"load once per gap": x["chunks_1_spans"], "register lifetime": 2 * a},
        ),
        "Permit spills at jump boundaries.",
    )
    put(
        "30",
        "Store complete 64-byte extents after the mark",
        Counts(
            {"regular entry": 4 * x["chunks_1_spans"]},
            {"quotient and cursor": 5 * a, "flush": 5 * t},
            {"larger stream": 4 * a},
        ),
        "The remainder and count become final only at the next mark.",
    )
    put(
        "31",
        "Classify the zero remainder explicitly",
        Counts(
            {"four data lanes": 12 * x["rem_1_hits"]},
            {"test": 2 * a, "rejoin": 2 * x["rem_1_hits"]},
            shifts=x["rem_1_changes"],
        ),
        "Even with zero remainder the inverse seed needs its advance.",
    )
    # Retain at least 14 instructions for return and the shared
    # epilogue. Each removed close is worth no more than 218 slots.
    short = Counts(
        {"final 64-byte reduction": 218 * t},
        {"six products and compaction": 23 * t, "8-byte finish": 38 * t},
        {"four keys": 64 * t},
        {"final chain": 6 * t},
    )
    carry = Counts(
        {"intermediate 64-byte reductions": 218 * (t - b)},
        {
            "state save and resume": 20 * t,
            "unmasked initial lanes": 10 * t,
            "unmarked tiles": 40 * x["empty"],
            "final block": 10 * b,
        },
        {"unreduced lanes": 128 * t},
        {"first-step work": 3 * t},
    )
    keep16 = Counts(
        {"final 64-byte reduction": 218 * t},
        {"six products": 18 * t, "16-byte finish": 69 * t},
        {"three keys": 48 * t},
        {"final chain": 6 * t},
    )
    for i, desc, update, policy in (
        ("32", "Carry four unreduced lanes to the next tile", carry, CARRY),
        ("33", "Reduce to eight bytes before the scalar close", short, COMPACT),
        ("34", "Reduce to sixteen bytes before the scalar close", keep16, COMPACT),
    ):
        put(
            i,
            desc,
            update,
            "Retain one finish per block in the carry form. Charge every partial call.",
            policy,
        )
    put(
        "35",
        "Close on each pair of complete tiles",
        Counts(
            {"alternate reduction": 218 * ((t - b) // 2)},
            {"pair test and saved lanes": 24 * t, "join": 9 * b},
            {"pair traffic": 64 * t},
            {"tile handoff": 6 * t},
        ),
        "Two CRC outputs are never needed within a Program.",
        CARRY,
    )
    # Reprice joint variants without adding two independent claims
    # against the same loads. Only the nonoverlapping parts combine.
    for i, (name, unit, proof) in enumerate(
        (
            ("Sentinel with shifted key", end.combine(key), True),
            ("Sentinel with original tile view", end.combine(front), frontok),
            ("Sentinel with rebased view", end.combine(unrestricted), True),
            ("Sentinel with narrow loop", end.combine(tight), True),
            ("Rebased view with shifted key", unrestricted.combine(key), True),
            (
                "Sentinel, rebased view and shifted key",
                end.combine(unrestricted).combine(key),
                True,
            ),
            ("Sentinel, narrow loop and shifted key", end.combine(tight).combine(key), True),
        ),
        36,
    ):
        put(
            str(i),
            name,
            unit,
            "Preserve the ordinary scalar finish and the original mark writer.",
            ok=proof,
        )
    for i, (name, bill, _, _, fit) in enumerate([candidates[k] for k in ("36", "38", "41", "42")]):
        for j, (desc, close, policy) in enumerate(
            (("compact close", short, COMPACT), ("carry lanes", carry, CARRY))
        ):
            put(
                str(43 + i * 2 + j),
                name + " with " + desc,
                bill.combine(close),
                "Pay for state or final reduction once. Addressing and terminal reduction have disjoint costs.",
                policy,
                fit,
            )
    assert len(candidates) == 50
    return candidates


def quote(c, book, control):
    baseline = control["cells"]["Offset"]
    assert book.output == control["output"]
    scale = X1 / book.output / 1e6
    p = book.rates
    u = p["issue"]
    cells = {}
    for key, (desc, q, why, policy, proof) in designs(c).items():
        before = {k: v * u for k, v in q.retired.items()}
        after = {k: v * u for k, v in q.new.items()}
        add = {k: v * p["hot"] for k, v in q.bytes_in.items()}
        serial = {k: v * p["clk"] for k, v in q.serial.items()}
        miss = q.shifts * p["miss"]
        assert sum(map(len, (after, add, serial))) == len({**after, **add, **serial})
        charge = {**after, **add, **serial, "outcome changes": CENTRAL * miss}
        retired = {k: FRACTION * s for k, s in before.items()}
        book.price(key, desc, before, retired, charge, policy, why)
        cell = book.entries[key]
        a = baseline["added"] + cell["cost"]["added"]
        r = baseline["removed"] + cell["cost"]["removed"]
        projected = ANCHOR - wall(r, a)
        delta = projected - baseline["now"]
        assert abs(ANCHOR - wall(baseline["removed"], baseline["added"]) - baseline["now"]) < 1e-9
        assert delta <= cell["free_ms"] + 1e-9
        cell.update(
            baseline=baseline["now"],
            total=projected,
            delta=delta,
            high=ANCHOR - wall(r, a + (HIGH - CENTRAL) * miss * scale) - baseline["now"],
            stress=ANCHOR - wall(0.90 * r, 1.25 * a),
            treatment=policy,
            proof=proof,
            raw=dict(
                old_ops=q.retired,
                new_ops=q.new,
                bytes=q.bytes_in,
                cycles=q.serial,
                changes=q.shifts,
            ),
            issue_budget=sum(q.retired.values()) - sum(q.new.values()),
            exposure=dict(removed=r, added=a),
        )
        cells[key] = cell
    return cells


def order(data):
    ranking = []
    for key, d in data["D"].items():
        j = data["J"][key]
        row = dict(
            id=key,
            policy=d["treatment"],
            eligible=d["proof"] and j["proof"],
            ceiling=d["free_ms"],
            charges=d["cost"]["added"],
            D=d["delta"],
            J=j["delta"],
            weak=min(d["delta"], j["delta"]),
            high=min(d["high"], j["high"]),
            stress=min(d["stress"], j["stress"]),
            name=d["name"],
        )
        assert abs(d["free_ms"] - j["free_ms"]) < 1e-10
        assert abs(d["cost"]["added"] - j["cost"]["added"]) < 1e-10
        ranking.append(row)
    return sorted(ranking, key=lambda v: (-v["weak"], v["id"]))


def choose(rows):
    eligible = [r for r in rows if r["eligible"] and r["weak"] >= 0.02]
    chosen = {}
    for r in eligible:
        chosen.setdefault(r["policy"], r["id"])
    return chosen


def run():
    ctrl = json.loads((ROOT / "f18/control-train.json").read_bytes())
    sample = json.loads((ROOT / "f18/runs.json").read_bytes())
    assert sample["split"] == "train"
    c = sample["counts"]
    data = {l: quote(c, Ledger(ctrl[l]["output"], l), ctrl[l]) for l in SHAPES}
    rows = order(data)
    picks = choose(rows)
    SAVE.mkdir(exist_ok=True, parents=True)
    buf = io.StringIO()
    w = csv.DictWriter(buf, fieldnames=list(rows[0]), delimiter="\t", lineterminator="\n")
    w.writeheader()
    for r in rows:
        w.writerow({k: f"{v:.9f}" if isinstance(v, float) else v for k, v in r.items()})
    (SAVE / "prices.json").write_text(json.dumps(data, sort_keys=True, indent=1) + "\n")
    (SAVE / "rank.tsv").write_text(buf.getvalue())
    (SAVE / "choice.json").write_text(json.dumps(picks, sort_keys=True) + "\n")
    print(len(rows), picks)


if __name__ == "__main__":
    run()
