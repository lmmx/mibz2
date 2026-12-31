"""Check actual spelling path by block and exercise the post-chase refusal through Read."""
import bz2
import csv
import random
import subprocess
import sys
from pathlib import Path

import apply_q
import apply_overlay
from collections import Counter, defaultdict
from receipts import RES, table
from stage import export, insert, instrument


def diagnostic(d):
    export(d)
    (apply_q if ARM=='q' else apply_overlay).change(d)
    instrument(d, False)
    if ARM=="overlay":
        mod = d/"src/open/out_tail_tour/overlay.rs"
        insert(mod,"let pages = self.tour.chase_pages(", 'crate::obs("q_attempt",end);')
        insert(mod,"let mut st = PageSettlement", 'crate::obs("q_chased",1);')
        insert(mod,"return Some((out, Some(crc)));",'crate::obs("q_ok",1);')
        insert(mod,"crate::settled_ranks_test::count(1);", 'crate::obs("q_fallback",1);',after=True)
        return
    ret = d/"src/open/out_tail_tour/retired.rs"
    insert(ret, "let pages = self.chase_pages(", 'crate::obs("q_attempt",end);')
    insert(ret, "let mut st = PageSettlement", 'crate::obs("q_chased",1);')
    insert(ret, "let result = spell();", """
        crate::obs("q_ok",usize::from(result.is_some()));
        crate::obs("q_fallback",usize::from(result.is_none()));""", after=True)


def check(w, key, raw, src, summary):
    log = w/(ARM+"-diag")/(key+".log")
    expected = raw if isinstance(raw, bytes) else raw.read_bytes()
    with log.open("w") as f:
        res = subprocess.run([w/"bin"/(ARM+"-diag"), src, "10", "65536", "16777216"],
                             stdout=subprocess.PIPE, stderr=f, check=True)
    assert res.stdout == expected
    # A retry really runs construction or evacuation twice. Charge both.
    counts = defaultdict(Counter)
    for line in log.read_text().splitlines():
        typ, bit, k, value = line.split()
        if typ == "event":
            counts[int(bit)][k] += int(value)
    rows = [dict(c, bit=b) for b, c in sorted(counts.items())]
    keys = "queued q_attempt q_chased q_ok q_fallback retry evac".split()
    by_key = {k: sum(r.get(k, 0) for r in rows) for k in keys}
    count = sum("q_attempt" in r for r in rows)
    summary.append([key, len(rows), by_key["queued"], count, *(by_key[k] for k in keys[1:])])
    if key == "wikidata":
        with (RES / "blocks.tsv").open() as f:
            stock = [r for r in csv.DictReader(f, delimiter="\t") if r["corpus"] == key]
        assert len(stock) == len(rows)
        for a, b in zip(stock, rows):
            assert int(a["bit"]) == b["bit"] and int(a["result"]) == b["result"]
            if a["route"] == "rank" and ARM == "overlay" and int(a["table"]) > int(a["n"])+16:
                assert int(a["evac"]) == b["evac"] and "q_attempt" not in b
            elif a["route"] == "rank":
                assert b["q_attempt"] == int(a["max_page_bytes"]) and b["q_ok"] == 1
                assert "evac" not in b
            elif a["route"] == "open":
                assert b["evac"] == int(a["evac"])
    return by_key


def test(w):
    summary = []
    d = w/(ARM+"-diag")
    d.mkdir(exist_ok=True)
    for key in ("wikidata", "wikidata-h06", "text", "pattern", "runs", "records", "random", "onebyte"):
        check(w, key, w/"corpus"/key, w/"corpus"/(key+".bz2"), summary)
    # More live letters give the last chunks enough slack to exercise Q.
    for alphabet in [0, 32, 128, 256]:
        rng = random.Random(7)
        units = []
        for i in range(15000):
            label = bytes([rng.randrange(alphabet)]) if alphabet and i%16 == 0 else b""
            unit = b'{"numeric-id":%07d,"snaktype":"value","type":"item"},' % rng.randrange(1000000, 10000000)
            units.append(unit + label + b" "*259)
        for tag, raw in (("expand", b"".join(units)), ("period", b"".join(units[:2000]).replace(b" "*259, b"")*8)):
            key = f"{tag}-{alphabet}"
            src = d/(key+".bz2")
            src.write_bytes(bz2.compress(raw))
            check(w, key, raw, src, summary)
    how = "intact_retry" if ARM=="q" else "rewire_retry"
    table(ARM+"-witness.tsv", f"input blocks queued attempted reserved_bytes chased finished {how} rebuilt evacuated", summary)
    assert sum(r[7] for r in summary) > 0, "no post-chase witness"


if __name__ == "__main__":
    ARM=sys.argv[3] if len(sys.argv)>3 else "q"
    assert ARM in ("q","overlay")
    if sys.argv[1] == "stage":
        diagnostic(Path(sys.argv[2]))
    else:
        test(Path(sys.argv[2]))
