# Self-count taxonomy adapted from #4219 counts.py at ae624fb3.
import csv
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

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
            ("::wire", "wire"),
            ("::induced_", "induct"),
            ("::eliminate_", "induct"),
            ("::chase_pages", "chase"),
            ("::run_out_u16", "chase"),
            ("::evacuate_to_edges", "evac"),
            ("::spell_", "spell"),
            ("::PageSettlement", "settle"),
        ]:
            if part in fn:
                return stage
        return "open_other"
    if fn in ("memcpy", "memmove", "memset") or fn.startswith(
        ("__memcpy", "__memset", "__memmove")
    ):
        return "libc_copy"
    return "remaining"


def extract(path):
    from physical import HASHES

    w = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    w.writerow(["layout", "file", "phase", *FIELDS])
    for layout in "DJ":
        for file in ("wikidata", "wikidata-h06"):
            src = path / f"{layout}-{file}.cg"
            result = json.loads(src.with_suffix(".json").read_text())
            assert result["hash"] == HASHES[file] and not result["err"]
            assert "LL cache: 2097152 B" in src.read_text()
            names, local, _, _, total = parse(src)
            rows = defaultdict(Counter)
            for key, value in local.items():
                rows[group(names[key])].update(value)
            rows["total"] = total
            for k, c in sorted(rows.items()):
                w.writerow([layout, file, k, *(c[v] for v in FIELDS)])


if __name__ == "__main__":
    extract(Path(sys.argv[1]))
