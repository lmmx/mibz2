"""Capture six extra events on the split control. Assert every original field is identical."""

import argparse
import bz2
import hashlib
from pathlib import Path
import random
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from census import DIGEST, read, small, verify_counts  # noqa: E402
from stage import ROOT, insert, stage  # noqa: E402
from verify import check, generated  # noqa: E402


def more(src):
    """Extend a disposable observer. All original counters and byte checks still run."""
    shutil.copyfile(HERE / "count.rs", src / "facts/extra.rs")
    f = src / "facts.rs"
    insert(f, "mod count;", "mod extra;")
    insert(f, "    inserted: bool,", "    pending: Option<usize>,\n    records: Vec<usize>,")
    old = f.read_text()
    for key, repl in [
        (
            "let costs = counts(tag, v);",
            "let costs = if tag < 14 {counts(tag,v)} else {extra::counts(tag,v)};",
        ),
        ("SCHEMA.join", "[SCHEMA.as_slice(),extra::SCHEMA.as_slice()].concat().join"),
        (
            "values: SCHEMA\n                    .iter()",
            "values: SCHEMA.iter().chain(extra::SCHEMA.iter())",
        ),
        (
            "if tag == 11 {",
            """if tag==6 {record(t,15,v);}
    if tag==18 {
        if let Some(a)=t.pending.take() {record(t,19,&[a,costs[0]]);}
        else {t.pending=Some(costs[0]);}
    }
    if tag == 11 {
        record(t,18,v);""",
        ),
    ]:
        assert old.count(key) == 1
        old = old.replace(key, repl)
    f.write_text(old + "\n" + (HERE / "trace.rs").read_text())
    obs = src / "open/observe.rs"
    insert(
        obs,
        "    crate::facts::observe(4, &raw);",
        """
    let mut singletons=vec![];
    let mut prev=0;
    for b in &k.bands {
        let end=b.end() as usize;
        if end==prev+1 {singletons.push(b.dst() as usize);}
        prev=end;
    }
    crate::facts::additions(sr,&singletons);""",
    )
    insert(
        obs, "            crate::facts::observe(5, &q);", "            crate::facts::ramp(a,&q);"
    )


def cases():
    """Crossings, exact fences, coincident cuts, short words, anchors and all tail pairs."""
    r = random.Random(1221)
    for ev in generated():
        if ev[0] == 6:
            yield [15, *ev[1:]]
        if ev[0] == 11:
            yield [18, *ev[1:]]
    for start in (0, 1, 16, 17, 32, 65534, 65535, 65536):
        for step in (1, 2, 5):
            for flag in (0, 1):
                bucket = list(range(start, start + 1024, step))
                yield [16, flag, len(bucket), *bucket]
    for k in (4095, 4096, 4097, 8191, 8192, 8193):
        for x in (1, 16):
            yield [14, 0, 2, x, *([16] * (k - 1)), 48, 33, 16]
    for i in range(80):
        ws = r.choices([1, 2, 7, 15, 16, 16, 33, 48], k=r.choice([1, 127, 4096, 7440]))
        yield [14, int(i % 7 == 0), sum(1 for x in ws if x > 32), *ws]
    for a in (0, 1, 15, 16, 17, 8190, 8191):
        for b in (0, 1, 15, 16, 17, 8190, 8191):
            yield [15, 1, 0, 1, 2, 17, 20, (a << 19) + 524287 if a else 0, b << 19, 0]
    for m in (96, 97, 191, 192, 65535, 65536, 65537, 899999, 900000):
        edge = [d for i in range(97) for d in range(i * m // 96 - 1, i * m // 96 + 2) if 0 <= d < m]
        for n in (0, 1, 20, 95, 96, 303):
            yield [17, m, r.randrange(m), *r.choices(edge, k=n)]
    for n in range(128, 194):
        for carry in (0, 4):
            for pos in (-1, 0, n - 3, n):
                data = list(range(n + carry))
                if pos >= 0 and pos + 4 <= len(data):
                    data[pos : pos + 4] = [1] * 4
                yield [18, carry, 0, *data]
    for a in range(65):
        for b in range(65):
            yield [19, a, b]


def reconcile(text):
    """A second extraction must agree even for fields unrelated to these five ideas."""
    names = text.splitlines()[0].split("\t")
    assert len(names) == len(set(names)), "repeated column name"
    verify_counts(text)
    original = read((HERE.parent / "results/counts.tsv").read_text())
    new = read(text)
    for base, row in zip(original, new, strict=True):
        assert all(row[k] == v for k, v in base.items())
        c = {k: int(v) for k, v in row.items()}
        if not c["m"]:
            assert not any(v for k, v in c.items() if k not in base)
            continue
        assert c["snap_capture"] + c["thin"] - c["inserted"] in (c["literals"], c["literals"] + 1)
        assert c["tested"] == c["puts"] == c["cold"] + c["both"]
        assert c["queues"] == c["buckets"] and c["queued"] == c["thin"]
        assert c["claimed"] + c["remaining"] == 95
        assert c["singletons"] <= c["bands"]
        assert c["pairs"] == c["tiles"] // 2 and c["combined"] <= c["adjacent_clean"]
        for label, scale in (("old", 2), ("fresh", 1)):
            assert sum(c[f"{label}{i}"] for i in range(1, 65)) == scale * c["combined"]
        assert sum(i * (c[f"old{i}"] - c[f"fresh{i}"]) for i in range(1, 65)) == 64 * c["promoted"]
    print("Every original column identical, 431/431 blocks including 233 Open.")


def collect(work, full):
    """Small Rust and Lean equality precedes any full-panel invocation."""
    exe = stage(work, more)
    members = list(small())
    src = work / "small.bz2"
    ref = work / "small.raw"
    src.write_bytes(b"".join(bz2.compress(b, 1) for b in members))
    ref.write_bytes(b"".join(members))
    traces = work / "small.events"
    data = subprocess.check_output([exe, src, ref, traces], text=True)
    assert len(read(data)) == len(members)
    lines = traces.read_text().splitlines()
    assert {int(x.split(" ", 1)[0]) for x in lines} == set(range(20))
    extra = work / "six.events"
    extra.write_text("".join(x + "\n" for x in lines if int(x.split(" ", 1)[0]) >= 14))
    print("real small traces", len(extra.read_text().splitlines()))
    check(work / "checked", extra, cases, HERE)
    if full:
        source = ROOT / "corpora/wikidata.bz2"
        raw = source.read_bytes()
        assert hashlib.sha256(raw).hexdigest() == DIGEST
        gold = work / "reference.raw"
        gold.write_bytes(bz2.decompress(raw))
        assert gold.stat().st_size == 209700196
        data = subprocess.check_output([exe, source, gold], text=True)
        (work / "observed.tsv").write_text(data)
        reconcile(data)
        (HERE / "results").mkdir(exist_ok=True)
        (HERE / "results/counts.tsv").write_text(data)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("work", type=Path)
    p.add_argument("--full", action="store_true")
    a = p.parse_args()
    collect(a.work.resolve(), a.full)
