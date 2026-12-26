"""Restore the Offset price for any admitted subset before charging changed pages."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from functools import cache

from admission import total
from batch_prices import FI, PATHS, PRICES, REALISED
from batch_screen import correct
from decline_census import DEV, ROOT
from direct_checks import estimates
from group_work import table
from lab import FLAGS, HOME, digest
from ordinals import section
from page_screen import get
from prices import ANCHOR, X1, Ledger, wall
from seal_prices import Direct, extension, price
from tile_control import ARCHIVE


@cache
def inputs(split):
    # The fixed snapshot from F11/F13 is used as is for all previous
    # acceptances. Width overflow and missing tags are charged separately.
    q = estimates(split)
    d = table(ROOT / f"spill-{split}.tsv")
    state = json.loads((ROOT / f"replay-{split}.json").read_bytes())
    files = [HOME / f"spill-{split}-{l}.jsonl" for l in FLAGS]
    assert {digest(f) for f in files} == {state["sha"]}
    rows = [json.loads(s) for s in files[0].read_text().splitlines()]
    for p, s, r in zip(q, d, rows, strict=True):
        assert p["u16_ok"] == r["active"] == s["active"]
        assert p["open"] == r["open"] and p["visits"] == s["visits"]
        assert p["raw_spill"] == s["raw_spill"] and s["eligible"]
        assert p["sq_vec129"] * 2 + p["sq_words129"] == r["crc"]["raw_mul"]
        assert p["whole8_exits"] == r["ideal"]["fast"]["head_read"]
        assert p["whole8_groups"] == r["ideal"]["fast"]["groups"]
    return list(zip(q, d, rows, strict=True))


@cache
def control(split):
    return tuple(i for i, (p, _, _) in enumerate(inputs(split)) if p["u16_ok"])


@cache
def base(split, l, take):
    triples = inputs(split)
    chosen = set(take)
    assert chosen and len(chosen) == len(take)
    size = len(triples)
    assert min(chosen) >= 0 and max(chosen) < size
    rows = [{**p, "u16_ok": int(i in chosen)} for i, (p, _, _) in enumerate(triples)]
    x = total(rows, "u16_ok")
    t = total(rows, "u16_try")
    q = total(rows)
    w = section(x, "whole8_")
    assert q["blocks"] == size == t["blocks"] and x["blocks"] == len(chosen)
    events = Counter()
    fast = Counter()
    hist = Counter()
    for i in take:
        r = triples[i][2]
        events.update(r["crc"])
        fast.update(r["ideal"]["fast"])
        hist.update(r["ideal"]["batch"])
    assert events["baseline"] == x["output"] and fast["head_read"] == w["exits"]
    book = Ledger(q["output"], l)
    # F12 plus the five significant F13 issuance corrections.
    paper = price(book, Direct("F", "I"), rows)
    scale = X1 / book.output / 1e6
    slot = scale * book.rates["issue"]
    paths = PATHS[l]
    origin = paths["control"]["paths"]
    page = paths[FI]["paths"]
    fall = extension(page, origin["to191"]["ops"], 6, book.rates, w) * scale
    d = {"continued": max(0, fall - paper["added"]["long excess"])}
    (prior,) = [p for p in PRICES if p["arm"] == FI and p["layout"] == l and p["split"] == "train"]
    changes = prior["producer_differences"]
    assert max(changes["literal"], 0) <= 2 and changes["selected"] == changes["long"] == 3
    d["literal"] = max(0, changes["literal"] - 2) * t["sq_literal_bands"] * slot
    d["short"] = max(0, changes["short"] - 21) * (t["sq_short_bands"] - t["scan_short"]) * slot
    d["SWAR"] = max(0, changes["swar"] - 21) * t["scan_short"] * slot
    d["LONG"] = max(0, t["sq_long_bands"] - 6 * t["old_long"]) * slot
    rm = paper["cost"]["removed"]
    ad = paper["cost"]["added"] + sum(d.values())
    fi = ANCHOR - wall(rm, ad)
    # F16 narrowing plus every F17 excess in the compiled Offset
    # comparison. The two arms shared insertions and CRC for either layout.
    rm += fast["narrow"] * slot * REALISED
    paths = get("f17/routes.json")[l]
    over, _, _ = correct("Offset", paths[FI], paths["Offset"], hist, book.rates)
    ad += (fast["exit_first"] + sum(over.values())) * slot
    batch = ANCHOR - wall(rm, ad)
    # F18 correction to the old mixed CRC path, even on new Programs.
    route = ARCHIVE[l]["reference"]
    low, high, last = route["previous"]
    jump = route["arcs"]["jump"]
    mixed = (
        (events["actions"] - events["marked"]) * (jump["base"] - last)
        + events["chunks_1_spans"] * jump["enter"]
        + events["post_groups"] * (high - low)
    )
    ad += mixed * slot
    now = ANCHOR - wall(rm, ad)
    if split in ("train", "held") and take == control(split):
        recorded = get(f"f18/control-{split}.json")[l]["cells"]
        assert abs(fi - recorded[FI]["old"]) < 1e-9, (fi, recorded[FI]["old"], d)
        expected = recorded["Offset"]
        for value, k in ((rm, "removed"), (batch, "old"), (ad, "added"), (now, "now")):
            assert abs(value - expected[k]) < 1e-9, (l, split, k, value, expected[k], over)
    # Add every CLMUL on the failed subset to the full stock bill.
    stock = 8 * q["crc_steps"]
    extra = t["sq_vec129"] * 2 + t["sq_words129"] - events["raw_mul"]
    read = events["output_read"] + q["output"] - x["output"]
    mul = events["poly_mul"] + extra + stock - events["stock_mul"]
    return dict(
        programs=len(take),
        output=book.output,
        removed=rm,
        added=ad,
        estimate=now,
        read=1 - read / q["output"],
        products=1 - mul / stock,
        read_bytes=read,
        multiplications=mul,
        speculative=extra,
        producer=d,
        groups=over,
        mixed=mixed,
        ideal_front=x["suffix"],
        credit=paper["cost"]["ceiling"] + slot * fast["narrow"],
        charge=paper["added"],
    )


def report(split):
    selected = control(split)
    all0 = tuple(range(len(inputs(split))))
    docs = {}
    for l in FLAGS:
        old = base(split, l, selected)
        new = base(split, l, all0)
        x = new["estimate"] - old["estimate"]
        docs[l] = dict(before=old, packed=new, increment=x)
        print(split, l, *(round(z, 6) for z in (old["estimate"], new["estimate"], x)), flush=True)
    (ROOT / f"base-{split}.json").write_text(json.dumps(docs, sort_keys=True, indent=1) + "\n")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", nargs="+", choices=(*DEV, "held"), default=DEV)
    a = p.parse_args()
    for split in a.split:
        report(split)
