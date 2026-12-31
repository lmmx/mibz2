"""Separate self work from inclusive entry charges. Never add the two scopes."""
import csv
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

from receipts import RES, table

FIELDS = "Ir Dr Dw I1mr D1mr D1mw ILmr DLmr DLmw Bc Bcm Bi Bim".split()


def parse(src):
    names = {}
    local, entry = defaultdict(Counter), defaultdict(Counter)
    calls = Counter()
    fn = callee = pending = None
    totals = None
    for line in src.read_text().splitlines():
        if line.startswith("events:"):
            assert line.split()[1:] == FIELDS
        elif line.startswith("totals:"):
            totals = Counter(dict(zip(FIELDS, map(int, line.split()[1:]))))
        elif line.startswith(("cfn=", "fn=")):
            p = re.fullmatch(r"(c?)fn=\((\d+)\)(?: (.*))?", line)
            assert p, line
            is_call, i, full = p.groups()
            if full:
                assert names.setdefault(i, full) == full
            if is_call:
                callee = i
            else:
                fn = i
        elif line.startswith("calls="):
            assert callee is not None
            calls[callee] += int(line.split()[0].split("=")[1])
            pending = callee
        elif line and (line[0].isdigit() or line[0] in "+-*"):
            fields = line.split()
            costs = dict(zip(FIELDS, map(int, fields[1:])))
            if pending is not None:
                entry[pending].update(costs)
                pending = None
            else:
                local[fn].update(costs)
    assert totals and sum(local.values(), Counter()) == totals
    return names, local, entry, calls, totals


def group(fn):
    if fn.startswith("mibz2::runs::ranks::"):
        return "rank_front"
    if fn.startswith("mibz2::runs::fill"):
        return "lf_fill"
    if fn.startswith("mibz2::bwt::room_segments"):
        return "lf_chase"
    if fn.startswith("mibz2::rle::"):
        return "rle"
    if fn.startswith("mibz2::crc::"):
        return "crc"
    if fn.startswith(("mibz2::block::", "mibz2::huff::")):
        return "read"
    if fn.startswith("mibz2::runs::"):
        return "runs_other"
    if fn.startswith(("mibz2::open::", "<mibz2::open::")):
        for part, stage in [
            ("::wire", "wire"), ("::induced_", "induct"), ("::eliminate_", "induct"),
            ("::chase_pages", "chase"), ("::run_out_u16", "chase"),
            ("::evacuate_to_edges", "evac"), ("::spell_", "spell"),
            ("::PageSettlement", "settle")
        ]:
            if part in fn:
                return stage
        return "open_other"
    if fn in ("memcpy", "memmove", "memset") or fn.startswith(("__memcpy", "__memset", "__memmove")):
        return "libc_copy"
    return "remaining"


def rows(w, label, corpus):
    stem = w/"cg"/(label+"-"+corpus)
    source = stem.with_suffix(".cg")
    ab = json.loads(stem.with_suffix(".json").read_text())
    expected = {r["corpus"]: r["hash"] for r in
                csv.DictReader((RES/"physical.tsv").read_text().splitlines(), delimiter="\t")}
    assert ab["hash"] == expected[corpus] and not ab["err"]
    assert ab["out"] == (209700196 if corpus == "wikidata" else 7937675)
    names, local, entry, calls, total = parse(source)
    stats, counts = defaultdict(Counter), Counter()
    for i, costs in local.items():
        stats[group(names[i])].update(costs)
    assert sum(stats.values(), Counter()) == total
    if corpus == "wikidata":
        assert all(stats[k]["Ir"] > 0 for k in ("rank_front","wire","chase","spell","crc"))
    else:
        assert stats["lf_chase"]["Ir"] > 0 and not stats["chase"]
    for i, costs in entry.items():
        for suffix, key in [
            ("<mibz2::open::Kernel>::run_ranks", "entry_ranks"),
            ("<mibz2::open::Kernel>::run_overlay", "entry_overlay"),
            ("mibz2::runs::ranks::front", "entry_front"),
            ("mibz2::open::out_tail_tour::spell_inline_long_avx2", "entry_hot_spell"),
            ("mibz2::bwt::room_segments::<32, 1, true>", "entry_lf"),
            ("mibz2::runs::fill", "entry_fill"),
            ("mibz2::rle::unrle_in_place", "entry_rle"),
        ]:
            if names[i] == suffix:
                counts[key] += calls[i]
                stats[key].update(costs)
    if corpus == "wikidata":
        assert counts["entry_ranks"] == counts["entry_front"] == 232, counts
    else:
        assert counts["entry_lf"] == 8
    stats["ALL"] = total
    for k, val in sorted(stats.items()):
        if val:
            yield [label, corpus, k, counts.get(k, "-"), *(val[v] for v in FIELDS)]


def main(w):
    all_rows = []
    for arm in ("base", "q", "overlay"):
        for layout in ("D", "J"):
            for corpus in ("wikidata", "text"):
                all_rows.extend(rows(w, arm+"-"+layout, corpus))
    table("callgrind.tsv", "arm corpus scope calls " + " ".join(FIELDS), all_rows)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
