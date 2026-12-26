"""F25. Charge metadata, padding and copy control separately on the F18 ledger."""

from __future__ import annotations

import csv
import io
import json
from dataclasses import dataclass, field

from page_prices import FACTOR, PRED
from prices import ANCHOR, SHAPES, X1, Ledger, wall
from tail_census import ROOT

SAVE = ROOT / "f25"


@dataclass
class Change:
    title: str
    prior: dict
    consumer: dict
    producer: dict = field(default_factory=dict)
    extra: int = 0
    bytes_in: int = 0
    storage: int = 0
    shifted: int = 0
    split: float = 0
    complexity: int = 0
    eligible: bool = True
    note: str = ""

    def join(self, t):
        assert self.prior.keys().isdisjoint(t.prior)
        assert self.consumer.keys().isdisjoint(t.consumer)
        return Change(
            self.title + " + " + t.title,
            {**self.prior, **t.prior},
            {**self.consumer, **t.consumer},
            {**self.producer, **t.producer},
            self.extra + t.extra,
            self.bytes_in + t.bytes_in,
            self.storage + t.storage,
            self.shifted + t.shifted,
            self.split + t.split,
            self.complexity + t.complexity + 1,
            self.eligible and t.eligible,
            self.note + " " + t.note,
        )


def data(split):
    return json.loads((ROOT / f"f24/{split}.json").read_bytes())


def variants(source):
    c = source["counts"]
    m = c["marked"]
    g = c["exits"]
    b = c["heads"]
    a = c["ready"]
    missed = c["marked"] - c["source16"]
    old = c["lines"]
    one = c["single"]
    odd = c["early"]
    pairs = (old - odd) // 2
    assert m >= odd >= one and pairs + odd == c["pairs"]
    align = source["alignment"]

    def split(stride, permitted=(0, 16, 32, 48)):
        # Alignment sensitivity only. Vec allocation does not in
        # general promise individual residues in the ordinary case.
        return sum(align[str(stride)][str(i)]["split"] for i in permitted) / len(permitted)

    peak = max(r["heads"] for r in source["blocks"])
    out = {}

    def head(
        key,
        title,
        stride,
        take,
        read,
        build,
        *,
        shifted=0,
        rank=1,
        eligible=True,
        alignment=1,
        note="",
        extra=0,
    ):
        allowed = (0, 32) if alignment == 32 else (0,) if alignment == 64 else (0, 16, 32, 48)
        assert stride % alignment == 0
        out[key] = (
            "field",
            Change(
                title,
                {k: m * v for k, v in take.items()},
                read,
                build,
                extra,
                (stride - 130) * b,
                (stride - 130) * peak,
                shifted,
                split(130) - split(stride, allowed),
                rank,
                eligible,
                note,
            ),
        )

    # Five instructions per action in both controls. Keep the
    # original 16-byte dictionary and the *entire* CRC bill.
    get = {"descriptor": 5}
    rounded = {**get, "round": 2}
    head(
        "D32",
        "Absolute tape start",
        136,
        get,
        {"offset load": m},
        {"field store": b},
        note="u32 start and u16 length, natural alignment.",
    )
    head(
        "D32E",
        "Store the byte immediately after the head",
        136,
        get,
        {"tail load": m},
        {"field store": b, "tail start": a},
        rank=2,
        note="For a true continuation start+128 is bounded by the certified end. Store zero otherwise.",
    )
    head(
        "D32Q",
        "Start and rounded span",
        136,
        rounded,
        {"offset load": m, "rounded load": m},
        {"field stores": 2 * b, "quantize": 2 * a},
        rank=2,
        note="u16 rounded end from the original start. Never truncate the absolute end.",
    )
    head(
        "D32K",
        "Start and 64-byte count",
        136,
        rounded,
        {"offset load": m, "count and scale": 3 * m},
        {"field stores": 2 * b, "quantize": 2 * a},
        rank=2,
        note="A u8 tail count fits through 254. Reconstruct the slice span.",
    )
    head(
        "D32H",
        "Start, rounded span, and end",
        140,
        {**rounded, "add start": 1},
        {"offset load": m, "rounded load": m, "end load": m},
        {"field stores": 3 * b, "round and end": 3 * a},
        rank=3,
        eligible=False,
        note="Carry both absolute source limits, gate overflow before using them.",
    )
    head(
        "D16",
        "u16 start with slow escape",
        132,
        get,
        {"offset load": m, "test": 2 * m, "late lookup": 5 * missed},
        {"store and clip": 3 * b},
        shifted=missed,
        rank=2,
        eligible=False,
        note="Use zero length on a true LONG to request the original bounds.",
    )
    head(
        "D18",
        "Packed 18-bit start and biased length",
        132,
        get,
        {"recover width": 2 * g, "offset shift": m},
        {"pack": 4 * b},
        rank=3,
        eligible=False,
        note="Optimistic bound under 256 KiB, no unproved truncation allowed.",
    )
    head(
        "D16B",
        "u16 start plus high bit from length",
        132,
        get,
        {"address test and join": 4 * m, "lookup": 5 * missed},
        {"store and test": 4 * b},
        shifted=missed,
        rank=3,
        eligible=False,
        note="Price all high offsets as slow even though one extra bit may help.",
    )
    head(
        "D64",
        "Read the whole header as u64",
        136,
        rounded,
        {"load and mask": g, "shift for start and end": 3 * m},
        {"form": 5 * b, "quantize": 2 * a},
        rank=2,
        note="One 64-bit little-endian header per record, decode width at every LONG.",
    )
    head(
        "DX",
        "Store extent in a separate u32 vector",
        130,
        get,
        {"secondary base and bounds": 4 * m},
        {"write address": 3 * b},
        extra=4 * b,
        rank=2,
        note="Secondary storage gets its own reserve and checks.",
    )
    out["DX"][1].storage = 4 * peak
    for alignment, size in ((16, 144), (32, 160), (64, 192)):
        # The header remains attached to its own bytes. Trailing
        # padding has explicit footprint even if a store is elided.
        head(
            f"A{alignment}",
            f"Absolute start aligned {alignment}",
            size,
            get,
            {"offset load": m},
            {"field store": b},
            alignment=alignment,
            rank=2,
            note="Align the whole record including metadata.",
        )
        head(
            f"A{alignment}Q",
            f"Start and span aligned {alignment}",
            size,
            rounded,
            {"offset load": m, "rounded load": m},
            {"field stores": 2 * b, "quantize": 2 * a},
            alignment=alignment,
            rank=3,
            note="Source alignment cannot align output.",
        )
    # Lower bounds for layouts with a different representation. Even
    # these optimistic variants pay for slots that are never visited.
    head(
        "DX4",
        "Compact four byte metadata vector",
        130,
        rounded,
        {"second bounds and load": 4 * m, "recover": 3 * m},
        {"pack": 4 * b},
        extra=4 * b,
        rank=3,
        eligible=False,
        note="Retain exact n, use 14 bits for biased span and 18 bits for address. Escape not free.",
    )
    out["DX4"][1].storage = 4 * peak
    head(
        "DE",
        "Unchanged n, prestore only rounded end",
        132,
        {"round": 2},
        {"rounded load": m},
        {"field store": b, "quantize": 2 * a},
        rank=1,
        note="Slot bounds and address still paid.",
    )
    head(
        "DLINE",
        "Separate fixed 64-byte metadata lines",
        130,
        get,
        {"second bounds and load": 4 * m},
        {"store": 2 * b},
        extra=64 * b,
        rank=4,
        note="One extra line per record even for a hole.",
    )
    out["DLINE"][1].storage = 64 * peak
    head(
        "DS",
        "Extra packed u32 starts for marked codes",
        130,
        get,
        {"index and indirection": 6 * m},
        {"store": 3 * a, "fill": b},
        extra=2 * b + 4 * a,
        rank=4,
        note="Every lookup needs a compact index.",
    )
    out["DS"][1].storage = max(2 * r["heads"] + 4 * r["ready"] for r in source["blocks"])

    # D: one line costs 18 slots. Two or more cost 16 plus
    # 12 per pair and nine more for an odd leftover. Set aside the
    # four mandatory data instructions per 64 B on *both* sides.
    # J has one extra slot on the single-line path. Ignore it here.
    ctl = 14 * one + 16 * (m - one) + 4 * pairs + 5 * (odd - one)
    line = old

    def loop(
        key,
        title,
        setup,
        step,
        turns,
        *,
        other=0,
        copies=0,
        slips=0,
        producer=0,
        extra=0,
        rank=1,
        eligible=True,
        note="",
    ):
        out[key] = (
            "loop",
            Change(
                title,
                {"loop control": ctl},
                {"setup": setup * m, "counted steps": step * turns, "other control": other},
                {"plan": producer},
                copies,
                extra,
                0,
                slips,
                0,
                rank,
                eligible,
                note,
            ),
        )

    loop(
        "S64",
        "One counted 64-byte step",
        7,
        3,
        line,
        note="Two bases, end and cursor, plus preheader. Advance, compare and backedge.",
    )
    loop(
        "B64",
        "Reverse 64-byte count",
        8,
        3,
        line,
        note="Visit last line first. Index update, comparison and branch.",
    )
    loop(
        "P64",
        "Advance two 64-byte pointers",
        7,
        4,
        line,
        note="Distinct moving source and destination bases.",
    )
    loop(
        "F64",
        "Checked iterators without zip",
        8,
        4,
        line,
        rank=2,
        note="Equal-sized iterators with an explicit last condition.",
    )
    loop(
        "R64",
        "Reverse iterator and backward source limit",
        9,
        4,
        line,
        rank=2,
        note="Pay for end rebasing and a checked last chunk.",
    )
    loop(
        "S32",
        "Count each 32-byte step",
        7,
        3,
        2 * line,
        rank=2,
        note="Same rounded byte count as the 64-byte copy.",
    )
    loop(
        "E32",
        "Transfer only 32-byte rounded suffix",
        9,
        3,
        c["visits_32"],
        rank=3,
        eligible=False,
        note="Changes rounded writes. No credit for omitted padding.",
    )
    loop(
        "S16",
        "Count each 16-byte transfer",
        7,
        3,
        4 * line,
        other=4 * line,
        rank=2,
        note="Double mandatory data slots.",
    )
    loop(
        "E128",
        "Back up odd tail by 64",
        10,
        3,
        c["pairs"],
        copies=c["extra_stores"],
        rank=2,
        note="Overwrites a proven part of the head with identical bytes.",
    )
    loop(
        "E128T",
        "End exactly on the final byte",
        11,
        3,
        c["pairs"],
        copies=c["extra_stores"],
        rank=3,
        eligible=False,
        note="May overlap as much as 127 B at the head. Physical end changes.",
    )
    for width in (128, 192, 256):
        excess = c[f"padded_{width}"] - c["physical"]
        loop(
            f"U{width}",
            f"Round every suffix to {width}",
            7,
            3,
            c[f"visits_{width}"],
            copies=excess,
            extra=(width - 112) * c["programs"],
            rank=3,
            eligible=False,
            note="Needs another guard and a larger initialized source pad. Optimistic bound.",
        )
    loop(
        "O128",
        "Peel one leading line if odd",
        13,
        4,
        pairs,
        other=3 * odd + 3 * (m - one),
        rank=2,
        note="Keep the parity branch and put its singleton before the loop.",
    )
    loop(
        "L128",
        "Specialize the one-line path",
        10,
        4,
        pairs,
        other=8 * (m - one) + 5 * (odd - one),
        rank=2,
        note="Pay for the split and one terminal odd copy, where needed.",
    )
    loop(
        "T128",
        "Inline one or two lines",
        11,
        4,
        pairs,
        other=9 * (m - one) + 5 * (odd - one),
        slips=c["single"] if one < source["chunks"]["2"] else source["chunks"]["2"],
        rank=3,
        note="One new two-line dispatch with all remaining actions on the old loop.",
    )
    loop(
        "T64",
        "Peel first 64 then count remaining",
        9,
        3,
        line - m,
        other=3 * (m - one),
        rank=2,
        note="Unconditional first line then simple count on a nonempty suffix.",
    )
    loop(
        "C128",
        "Copy pairs from a pre-rounded extent",
        12,
        4,
        pairs,
        other=6 * odd + 2 * m,
        producer=2 * a,
        extra=2 * b,
        rank=3,
        note="Stores a second 16-bit quantity per head.",
    )
    out["C128"][1].storage = 2 * peak
    loop(
        "CALL",
        "Out-of-line tail copy",
        12,
        3,
        line,
        other=7 * m,
        rank=4,
        eligible=False,
        note="One call plus dispatch and register pressure. The no-call gate excludes it.",
    )
    loop(
        "TWICE",
        "Assemble a second compact tail tape",
        10,
        3,
        line,
        copies=c["storage_64"],
        producer=6 * a,
        extra=4 * b,
        rank=5,
        eligible=False,
        note="An additional tape would have to preserve padding and edit semantics.",
    )
    out["TWICE"][1].storage = max(r["storage_64"] + 4 * r["heads"] for r in source["blocks"])
    # Combine only non-overlapping savings with a common simple
    # 64-byte count. The combination gets no free shared instruction.
    for descriptor in ("D32", "D32Q", "D32K", "D64", "A16Q", "A32Q", "A64Q"):
        for method in ("S64", "B64", "T64"):
            out[descriptor + "_" + method] = ("both", out[descriptor][1].join(out[method][1]))
    return out


def quote(split):
    records = data(split)
    offers = variants(records)
    old = json.loads((ROOT / f"f18/control-{split}.json").read_bytes())
    result = {}
    for l, ctrl in old.items():
        before = ctrl["cells"]["Offset"]
        book = Ledger(ctrl["output"], l)
        z = book.rates
        u = z["issue"]
        scale = X1 / ctrl["output"] / 1e6
        for key, (family, bill) in offers.items():
            free = {k: v * u for k, v in bill.prior.items()}
            recover = {k: FACTOR * v for k, v in free.items()}
            costs = {k: v * u for k, v in bill.consumer.items()}
            costs.update({k: v * u for k, v in bill.producer.items()})
            assert len(costs) == len(bill.consumer) + len(bill.producer)
            # Charge payload copies in full, even copies that overlap.
            costs.update(
                {
                    "transfer bytes": z["copy"] * bill.extra,
                    "extra metadata": z["hot"] * bill.bytes_in,
                    "new rare outcomes": z["miss"] * PRED * bill.shifted,
                }
            )
            book.price(key, bill.title, free, recover, costs, family, bill.note)
            row = book.entries[key]
            rm = before["removed"] + row["cost"]["removed"]
            ad = before["added"] + row["cost"]["added"]
            total = ANCHOR - wall(rm, ad)
            delta = total - before["now"]
            assert delta <= row["free_ms"] + 1e-9
            risk = z["miss"] * (1 - PRED) * bill.shifted * scale
            lines = 0.25 * z["clk"] * bill.split * scale
            row.update(
                family=family,
                control=before["now"],
                total=total,
                delta=delta,
                stress=ANCHOR - wall(0.9 * rm, 1.25 * ad),
                high=ANCHOR - wall(rm, ad + risk) - before["now"],
                alignment=ANCHOR - wall(rm + lines, ad) - before["now"],
                combined=dict(removed=rm, added=ad),
                eligible=bill.eligible,
                extra=bill.storage,
                complexity=bill.complexity,
                raw=dict(
                    old=bill.prior,
                    consumer=bill.consumer,
                    producer=bill.producer,
                    payload=bill.extra,
                    metadata=bill.bytes_in,
                    missed=bill.shifted,
                    split=bill.split,
                    fast=sum(bill.prior.values()) - sum(bill.consumer.values()),
                    setup=sum(bill.producer.values()),
                ),
            )
        result[l] = book.entries
    assert result.keys() == SHAPES.keys()
    return result


def rank(prices):
    def gain(k):
        return min(v[k]["delta"] for v in prices.values())

    def order(k):
        d = prices["D"][k]
        return (-gain(k), d["extra"], d["complexity"], k)

    keys = sorted(prices["D"], key=order)
    picks = {}
    for family in ("field", "loop"):
        ok = [
            k
            for k in keys
            if prices["D"][k]["family"] == family and prices["D"][k]["eligible"] and gain(k) > 0
        ]
        if ok:
            picks[family] = ok[0]
    if len(picks) == 2:
        key = picks["field"] + "_" + picks["loop"]
        if key in keys and all(
            r[key]["eligible"] and r[key]["delta"] > max(r[v]["delta"] for v in picks.values())
            for r in prices.values()
        ):
            picks["both"] = key
    return keys, picks


def summary(p, keys, picks):
    out = io.StringIO()
    w = csv.writer(out, delimiter="\t", lineterminator="\n")
    w.writerow(
        "id family allowed free_ms paid_x1_ms D J D_total J_total high stress alignment peak_extra_B rank action description".split()
    )
    for i, key in enumerate(keys):
        d, j = p["D"][key], p["J"][key]
        w.writerow(
            [
                key,
                d["family"],
                int(d["eligible"]),
                *(
                    f"{x:.9f}"
                    for x in (
                        d["free_ms"],
                        d["cost"]["added"],
                        d["delta"],
                        j["delta"],
                        d["total"],
                        j["total"],
                        min(d["high"], j["high"]),
                        min(d["stress"], j["stress"]),
                        min(d["alignment"], j["alignment"]),
                    )
                ),
                d["extra"],
                i + 1,
                "build" if key in picks.values() else "priced",
                d["name"],
            ]
        )
    return out.getvalue()


if __name__ == "__main__":
    cells = quote("train")
    order, choice = rank(cells)
    SAVE.mkdir(exist_ok=True)
    (SAVE / "prices.json").write_text(json.dumps(cells, sort_keys=True, indent=1) + "\n")
    (SAVE / "rank.tsv").write_text(summary(cells, order, choice))
    (SAVE / "choice.json").write_text(json.dumps(choice, sort_keys=True) + "\n")
    print(len(order), choice)
