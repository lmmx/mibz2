"""Check extraction on real small members, then collect all 431 Wikidata blocks."""

from pathlib import Path
import argparse
import bz2
import csv
import hashlib
import io
import os
import random
import subprocess
import sys

from stage import HERE, ROOT, stage
from verify import check

DIGEST = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
COSTS = ROOT / "research/cost-map/results/block-costs.tsv"
RANKS = HERE.parent / "rank-gap-streams/results/rust-1.99.1/counts.tsv"


def small():
    """Generate small compressed-member payloads spanning run and alphabet sizes."""
    r = random.Random(1220)
    for i in range(9):
        rows = []
        for _ in range(880):
            a, b = r.randrange(1 << (i + 2)), r.randrange(1 << (i + 1))
            suffix = bytes([65 + r.randrange(26)]) * r.choice([1, 1, 1, i + 4])
            rows.append(
                b'{"article_id":%d,"name":"some interesting article","types":["Q%d"],'
                b'"site":"%s"}\n' % (a, b, suffix)
            )
        yield b"".join(rows)[: -i - 1]
    yield bytes(range(256)) * 2
    yield b"1111222223333334444444"


def read(text):
    """Read the tab-separated census without numeric conversions."""
    return list(csv.DictReader(io.StringIO(text), delimiter="\t"))


def verify_counts(result):
    """Reconcile identities per block and in the independent parameter grid."""
    costs = read(COSTS.read_text())
    ranks = {int(x["block"]): x for x in read(RANKS.read_text())}
    rows = read(result)
    assert len(rows) == len(costs) == 431 and len(ranks) == 233
    for b, (row, cost) in enumerate(zip(rows, costs, strict=True)):
        r = {k: int(v) for k, v in row.items()}
        assert b == r["block"] == int(cost["block"])
        assert r["output"] == int(cost["out_bytes"])
        assert r["symbols"] == int(cost["huff_syms"])
        assert (r["thin"] != 0) == (b in ranks) == bool(int(cost["is_open"])), b
        if b not in ranks:
            continue
        rk = ranks[b]
        for key, col in [
            ("m", "m"),
            ("raw", "n"),
            ("steps", "steps"),
            ("contacts", "final_nodes"),
            ("bands", "bands"),
            ("puts", "puts"),
            ("codes", "tour_len"),
            ("pages", "num_pages"),
            ("long_bands", "bands_long"),
        ]:
            assert int(cost[col]) == r[key], (b, key, r[key], cost[col])
        for key, col in [
            ("bottom", "domain_gaps"),
            ("top", "image_gaps"),
            ("thin", "thin_runs"),
            ("m", "m"),
        ]:
            assert int(rk[col]) == r[key], (b, key, r[key], rk[col])
        assert r["longs"] == int(cost["long_spells"]) + r["legacy_inner"], b
        assert r["pb6"] <= r["longs"]
        assert r["tickets"] == r["longs"]
        assert r["small"] + r["medium"] + r["large"] == r["clips"]
        assert r["contact_rows"] == r["rows"] == r["codes"] == r["m"]
        assert r["exceptions"] + r["units"] == r["thin"]
        assert r["literals"] <= int(rk["runs"]) <= r["literals"] + 1
    sweep = read((COSTS.parent / "param-sweep-grid.tsv").read_text())
    (point,) = (r for r in sweep if r["limit"] == r["inline"] == "16")
    assert int(point["long_spells"]) == sum(int(r["longs"]) for r in rows)
    print("431 blocks, all 233 Open blocks and integer identities reconciled", file=sys.stderr)


def collect(work, full=False):
    """Build the observer, verify the reference counts and optionally count Wikidata."""
    exe = stage(work)
    inputs = list(small())
    (work / "small.bz2").write_bytes(b"".join(bz2.compress(b, 1) for b in inputs))
    (work / "small.raw").write_bytes(b"".join(inputs))
    trace = work / "sample.txt"
    text = subprocess.check_output([exe, work / "small.bz2", work / "small.raw", trace], text=True)
    (work / "small.tsv").write_text(text)
    assert len(read(text)) == len(inputs)
    assert set(int(x.split(" ", 1)[0]) for x in trace.read_text().splitlines()) == set(range(14))
    check(work / "check", trace)
    if full:
        source = ROOT / "corpora/wikidata.bz2"
        assert hashlib.sha256(source.read_bytes()).hexdigest() == DIGEST
        gold = work / "reference.raw"
        gold.write_bytes(bz2.decompress(source.read_bytes()))
        result = subprocess.check_output(
            [exe, source, gold],
            text=True,
            env=dict(os.environ, FACTS_TRAIN=str(work / "prices.bin")),
        )
        assert gold.stat().st_size == 209700196
        (work / "observed.tsv").write_text(result)
        verify_counts(result)
        (HERE / "results").mkdir(exist_ok=True)
        (HERE / "results/counts.tsv").write_text(result)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("work", type=Path)
    p.add_argument("--full", action="store_true")
    a = p.parse_args()
    collect(a.work.resolve(), a.full)
