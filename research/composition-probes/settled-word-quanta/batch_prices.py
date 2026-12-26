"""F16. Incremental prices at actual F13 group starts. No decoder, clocks or PMU."""

from __future__ import annotations

import csv
import io
import json
from dataclasses import dataclass

from admission import total
from direct_checks import estimates
from ordinals import section
from prices import ANCHOR, EFF, SHAPES, X1, Ledger, R, wall
from seal_prices import Direct, extension, price

SAVE = R / "f16"
FI = "FIUW8"
TRAIN = json.loads((R / "f15/full.json").read_bytes())
PRICES = json.loads((R / "f13/prices.json").read_bytes())
PATHS = json.loads((R / "f13/routes.json").read_bytes())
# The fraction of actual changes charged at the archived 3.65 ns.
# These are scenarios, not estimates of the i9 hardware predictor.
LOW, CENTRAL, HIGH = 0.25, 0.60, 1.00
# Never count an issue slot as a full cycle.
REALISED = 0.85


@dataclass(frozen=True)
class Form:
    mode: str
    k: int = 8
    narrow: bool = True

    @property
    def key(self):
        return f"{self.mode}-{self.k}" + ("n" if self.narrow else "u")


def forms():
    # Deliberately include ablations, alternative group sizes, independent
    # producer work, and tests of the width rather than the literal prefix.
    for k in (4, 8, 16):
        yield Form("Offset", k)
        yield Form("Vector", k, False)
        yield Form("Vector", k)
        yield Form("Repeat", k)
        yield Form("First", k)
        yield Form("Below16", k)
        yield Form("Short", k)
    for mode in (
        "Equal",
        "Integer",
        "Split",
        "Initial",
        "Runs",
        "Lead4",
        "Alias",
        "Tag",
        "Prepared",
        "View",
        "Pair",
        "Cells",
        "VectorCRC",
        "JumpNext",
        "TailVector",
        "Scalar",
    ):
        yield Form(mode)


def baseline(items, layout, split, k):
    """F13 in the absence of a change, repricing the group size if needed."""
    q = total(items)
    x = total(items, "u16_ok")
    w = section(x, f"whole{k}_")
    (old,) = [p for p in PRICES if p["arm"] == FI and p["layout"] == layout and p["split"] == split]
    b = Ledger(q["output"], layout)
    prior = price(b, Direct("F", "I", k=k), items)
    d = old["debits"].copy()
    a = PATHS[layout][FI]["paths"]
    c = PATHS[layout]["control"]["paths"]
    # Keep observed per-LONG op counts, change only the mix and counts.
    # Short extrapolations retain 8 instructions per position and the
    # same layout-specific shared cost, as in F12.
    scale = X1 / b.output / 1e6
    d["continuation excess"] = max(
        0, extension(a, c["to191"]["ops"], 6, b.rates, w) * scale - prior["added"]["long excess"]
    )
    assert prior["short_ops"] == 8 * k + (a["short"]["ops"] - 64)
    assert d["small exit excess"] == d["short excess"] == 0
    removed = prior["cost"]["removed"]
    added = prior["cost"]["added"] + sum(d.values())
    saving = ANCHOR - wall(removed, added)
    if k == 8:
        assert abs(saving - old["corrected"]) < 1e-10
    return dict(
        output=b.output,
        paths=dict(short=prior["short_ops"], jump=prior["jump_ops"]),
        cost=dict(removed=removed, added=added),
        saved=saving,
        groups=w["groups"],
        exits=w["exits"],
        views=w["views"],
        chosen=w["selected"],
        pages=x["pages"],
        raw=q["raw"],
        bands=q["bands"],
        visits=x["visits"],
        blocks=x["blocks"],
    )


def scenarios(ledger, item, base, ref, shifts):
    # Sum the actual costs before applying the shared composed adjustment.
    # In particular an incremental improvement can occur even when the
    # adjusted standalone estimate is smaller than the overhead of a port.
    shape = item["cost"]
    miss = ledger.rates["miss"] * shifts * X1 / ledger.output / 1e6
    g = base["cost"]
    removed = g["removed"] + shape["removed"]
    added = g["added"] + shape["added"]

    def saving(fraction):
        return ANCHOR - wall(removed, added + (fraction - CENTRAL) * miss)

    combined = saving(CENTRAL)
    alone = item["free_ms"]
    prior_net = g["removed"] - g["added"]
    old = ref["cost"]
    prior_improvement = prior_net - (old["removed"] - old["added"])
    item["increment_ceiling"] = alone + 4 * EFF * max(0, prior_improvement) / 10
    item["net_core"] = removed - added
    item["total"] = combined
    item["increment"] = combined - ref["saved"]
    item["at_low"] = saving(LOW) - ref["saved"]
    item["at_high"] = saving(HIGH) - ref["saved"]
    item["stress"] = ANCHOR - wall(0.90 * removed, 1.25 * added)
    item["new_miss_allowance"] = (
        CENTRAL + (prior_improvement + shape["removed"] - shape["added"]) / miss if miss else None
    )
    assert item["increment"] <= item["increment_ceiling"] + 1e-9


def quote(book, f, counts, b, ref):
    k, mode = f.k, f.mode
    g = counts["groups"][str(k)]
    gap = counts["gaps"]
    assert b["groups"] == g["complete"] and b["exits"] == g["exits"]
    assert b["chosen"] == g["selected"] and b["blocks"] == counts["active"]["blocks"]
    assert g["tests"] == g["complete"] + g["exits"]
    assert g["shorts"] + g["exact_short"] == counts["active"]["shorts"]
    v = book.rates
    u, h, c, m = (v[t] for t in ("issue", "hot", "clk", "miss"))
    # F13 already credits (3k-4) issue slots on a complete group. Limit
    # the maximum credit to the original work still being paid, even in
    # the hypothetical where the literal test and store are free.
    full = min(k * v["short"] - (3 * k - 4) * u, b["paths"]["short"] * u)
    assert full > 0
    tests, hits, shifts = g["tests"], g["literal"], g["changed"]
    A, S, C = {}, {}, {}
    cls = 4 if k <= 8 else 5
    pack = 7 if k <= 8 else 10
    head = 0
    cap = 0
    activity = "literal"
    name = mode
    risk = "branch and constant lifetimes"
    note = "Only codes 512..767 have the original low byte."
    # Count once for each active position or real view. A 16-code group
    # needs a second offset proof midway, as the view has 128 spare bytes.
    first = g["exit_first"]
    narrow = g["narrow"]
    spare = k - 1
    if k == 16:
        narrow = max(0, narrow - g["complete"] - g["exit_other"])
        spare -= 1
    if mode in ("Offset", "View", "Pair", "Cells", "VectorCRC", "JumpNext", "TailVector", "Scalar"):
        tests = hits = shifts = 0
        activity = "scalar"
        name = "One u16 offset for a whole short group"
        note = "Initial view bound plus 128 bytes covers all eight destinations."
        risk = "proved offset may not lower without extra guards"
        if mode == "View":
            name = "Prove one output interval for the entire view"
            narrow = max(0, g["shorts"] - b["views"])
            C["variable end proof"] = (4 * b["views"] + g["tests"]) * u
            note = "Even if the proof hoists, carry an end register."
        elif mode == "Pair":
            name = "One proof per pair of stores"
            narrow = g["complete"] * (k // 2) + g["exit_narrow"] // 2
            note = "Smaller dependency span. Partial pairs charged at half coverage."
        elif mode == "Cells":
            name = "Rebase the cell table so raw literals have high byte zero"
            C["adjust source"] = b["visits"] * u
            C["map changes"] = b["bands"] * u
            note = "Adding the bias back costs a slot on every code."
        elif mode == "VectorCRC":
            name = "Feed literal packs straight to the reverse CRC recurrence"
            # A short pack is not a complete 64-byte CRC group. Even ideal
            # stitching can retire at most its own bytes. Pay alignment,
            # position, action and one vector at the dirty end per pack.
            A["CRC on hits"] = k * g["literal"] * v["crc"]
            S["aligned CRC"] = A["CRC on hits"] * g["aligned8"] / g["literal"]
            C["sub-group actions"] = g["literal"] * (v["ticket"] + v["cursor"] + 12 * u)
            C["tests"] = (4 * u) * g["tests"]
            shifts = g["changed"]
            note = "Assume every eight-byte aligned pack can contribute separately."
        elif mode == "JumpNext":
            name = "Use a zero-gap successor bit on the existing CRC action"
            A["jump setup"] = gap["zero"] * b["paths"]["jump"] * u
            S["jump dispatch"] = gap["zero"] * 10 * u
            C["test next and write"] = gap["actions"] * 5 * u
            shifts = 2 * gap["adjacency_runs"]
            note = "Seeds still need applying to both spans."
        elif mode == "TailVector":
            name = "Validate a partial group at an exact page tail"
            A["short suffix"] = g["exact_short"] * 13 * u
            S["short suffix"] = A["short suffix"] * 0.45
            C["masked final loads"] = 16 * u * (b["pages"] + g["exact_long"])
            C["masked tail stores"] = g["exact_short"] * 3 * u
            shifts = g["exact_long"]
            note = "Grant near half the old suffix work even though LONG may intervene."
        elif mode == "Scalar":
            name = "One high-byte gate on each literal position"
            potential = max(0, counts["active"]["raw_literal"] - g["exact_short"])
            A["literal load and width"] = 3 * u * potential
            S["literal load and width"] = 2 * u * potential
            C["gate"] = 2 * u * g["shorts"]
            shifts = 2 * (g["shorts"] - potential)
            note = "Even crediting two slots per literal, every position still tests."
    elif mode in ("Short", "Below16"):
        activity = "width"
        name = (
            "One exact all-short proof"
            if mode == "Short"
            else "One top-bit rejection of width 16 and LONG"
        )
        if mode == "Short":
            hits, shifts = g["complete"], g["all_short_changes"]
            cls += 1
        else:
            hits, shifts = g["below16"], g["small_changes"]
            cls -= 1
        A["comparison pairs"] = hits * 2 * k * u
        S["comparison pairs"] = hits * k * u
        C["duplicated path"] = 0.5 * u * g["exits"]
        note = "At best remove cmp and ja. Retain an explicit mask for safe indexing."
        risk = "wide proof and scalar duplicate"
    else:
        if mode == "Repeat":
            name = "After any complete group, vector test for raw literals"
            tests, hits, shifts = g["repeat"], g["repeat_lit"], g["repeat_site_changes"]
            C["first group split"] = 2 * u * g["first"]
            note = "Peel the first body. Charge the join and larger loop."
        elif mode == "First":
            name = "Vector literal test only at a view entrance"
            tests, hits, shifts = g["first"], g["first_hits"], g["first_site_changes"]
            C["join"] = u * tests
        elif mode == "Integer":
            name = "Two 64-bit literal masks and integer extraction"
            cls, pack = 8, 14
            risk = "shift and mask dependency"
        elif mode == "Equal":
            name = "Byte equality and movemask for literal-only packs"
            cls = 6
        elif mode == "Vector":
            name = "Exclusive-or and vector bit test on the high bytes"
        elif mode == "Split":
            name = "Gate second half by four literal codes"
            C["first four"] = 4 * u * tests
            shifts = g["prefix_changes"] + g["suffix_changes"]
            tests, cls = g["prefix_hits"], 4
            note = "Two branches. Extract a full pack only if both pass."
        elif mode == "Initial":
            name = "Gate the vector check by the first literal"
            C["first code"] = 3 * u * tests
            shifts = g["initial_changes"] + g["initial_rest_changes"]
            tests = g["first_literal"]
        elif mode == "Runs":
            name = "Test only after a prior all-literal group"
            C["maintain evidence"] = 3 * u * g["shorts"]
            tests, hits, shifts = g["follows_lit"], g["following_hits"], g["after_hit_changes"]
            note = "The ordinary stores do not produce a previous-all-literal flag."
        elif mode == "Lead4":
            name = "Emit four direct literals if the prefix alone matches"
            hits, shifts = g["prefix_hits"], g["prefix_changes"]
            cap = 4
            C["rejoin halfway"] = 3 * u * hits
            note = "Keep short expansion and possible LONG exit from position four."
        elif mode == "Alias":
            name = "Privatise edited one-byte copies as raw aliases"
            hits, shifts = g["one"], g["width_one_changes"]
            C["late aliases"] = 3 * u * b["raw"] + 2 * u * b["blocks"] * 256
            note = "Allow the complete width-one class on re-encoding. Credit all new hits."
        elif mode == "Tag":
            name = "Build a literal bit plane during page construction"
            C["plane"] = b["visits"] * (2 * u + h)
            C["read misaligned bits"] = 2 * u * tests
            cls = 2
            note = "Page starts move after every LONG. Read an unaligned bit range."
        elif mode == "Prepared":
            name = "Do a complete packing pass after sparse returns"
            C["read and fill"] = b["visits"] * (3 * u + 4 * h)
            C["map next"] = b["pages"] * 12 * u
            cls, pack = 2, 6
            note = "Pay the additional sequential pass and the packed stream read."
        else:
            raise ValueError(f)
        n = cap or k
        A["remaining scalar work"] = hits * full * n / k
        S["remaining scalar work"] = A["remaining scalar work"]
        narrow -= (spare if n == k else n) * hits
        # For any fixed 64-byte displacement, exactly (n-1) of 64
        # residues split. Use the largest observed over all displacements.
        offsets = [g[f"offset_{i:02}"] for i in range(64)]
        freq = max(sum((offsets + offsets)[i : i + n - 1]) for i in range(64)) / g["literal"]
        C["pack and output"] = pack * u * hits
        C["unknown split"] = max(freq, (n - 1) / 64) * c * hits
        C["lost reuse on rejection"] = 2 * k * h * (tests - hits)
        head = 3
    if tests:
        C["classify"] = cls * u * tests
        C["constant setup"] = max(head, 1) * u * b["pages"]
    if shifts:
        C["changed decisions"] = CENTRAL * m * shifts
    if f.narrow:
        assert narrow >= 0
        A["offset"] = narrow * u
        S["offset"] = REALISED * narrow * u
        C["empty exit"] = first * u
    tag = f.key
    book.price(tag, name, A, S, C, risk, note)
    e = book.entries[tag]
    e.update(
        mode=mode,
        k=k,
        narrow=f.narrow,
        activity=activity,
        facts=dict(
            tests=tests,
            hits=hits,
            shifts=shifts,
            spared=narrow if f.narrow else 0,
            cls=cls if tests else 0,
            pack=pack if activity == "literal" else 0,
        ),
    )
    scenarios(book, e, b, ref, shifts)
    return e


def rank(cells):
    order = []
    for tag in cells["D"]:
        pair = [cells[l][tag] for l in SHAPES]
        row = dict(tag=tag, activity=pair[0]["activity"], name=pair[0]["name"])
        for key in ("increment_ceiling", "increment", "total", "at_low", "at_high", "stress"):
            for layout, e in zip(SHAPES, pair):
                row[key + "_" + layout] = e[key]
        row["weaker"] = min(t["increment"] for t in pair)
        row["positive"] = row["weaker"] > 0
        row.update(pair[0]["facts"])
        order.append(row)
    return sorted(order, key=lambda r: -r["weaker"])


def main():
    items = estimates("train")
    data, bases = {}, {}
    for layout in SHAPES:
        b = {k: baseline(items, layout, "train", k) for k in (4, 8, 16)}
        book = Ledger(b[8]["output"], layout)
        for f in forms():
            quote(book, f, TRAIN, b[f.k], b[8])
        data[layout] = book.entries
        bases[layout] = b
    order = rank(data)
    assert len(order) == 37
    buf = io.StringIO()
    w = csv.DictWriter(buf, list(order[0]), delimiter="\t", lineterminator="\n")
    w.writeheader()
    for r in order:
        w.writerow({k: f"{v:.9f}" if isinstance(v, float) else v for k, v in r.items()})
        print(
            f"{r['tag']:18} {r['increment_D']:+.4f} {r['increment_J']:+.4f}  {r['at_high_J']:+.4f}"
        )
    SAVE.mkdir(exist_ok=True, parents=True)
    for key, obj in (("prices", data), ("base", bases)):
        (SAVE / (key + ".json")).write_text(json.dumps(obj, sort_keys=True, indent=1) + "\n")
    (SAVE / "rank.tsv").write_text(buf.getvalue())


if __name__ == "__main__":
    main()
