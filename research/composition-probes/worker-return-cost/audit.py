"""Offline integrity checks. Compare regenerated TSVs without editing the evidence."""

import contextlib
import gzip
import hashlib
import io
import json
import tempfile
from pathlib import Path

import bounds
import counters
import critical
import distinct
import model
import timing
from physical import DATA, HASHES

assert __debug__


def check():
    lengths = model.read("lengths.tsv")
    clocks = model.read("roles.tsv")
    assert len(clocks) == 36 and abs(model.decoder - 176.25) < 1e-8
    assert all(
        sum(float(v) for k, v in row.items() if k.startswith("decoder")) > 0 for row in clocks
    )
    expected = {
        line.split()[0]: line.split()[2:] for line in (DATA / "inputs.tsv").read_text().splitlines()
    }
    assert set(expected) == set(HASHES)
    for c, (n, digest) in expected.items():
        blocks = [r for r in lengths if r["corpus"] == c]
        assert sum(int(r["bytes"]) for r in blocks) == int(n)
        assert [int(r["block"]) for r in blocks] == list(range(len(blocks)))
        for l in "DJ":
            assert len(model.data(l, c)) == len(blocks)
    ids = model.read("distinct.tsv")
    assert [{k: v for k, v in r.items() if k != "sha256"} for r in ids] == [
        r for r in lengths if r["corpus"] in ("wikidata", "wikidata-h06")
    ]
    distinct.check(ids)
    exact = model.read("sweep-exact.tsv")
    assert len(exact) == 79 and sum(r["result"] != "ok" for r in exact) == 54
    assert hashlib.sha256((DATA / "sweep-exact.tsv").read_bytes()).hexdigest() == (
        "aaa3875773a8bd3480a6b70b773706ebd9c6b170f27ea9354f62fa36329d643c"
    )
    for r in exact:
        if r["input"] in expected:
            assert [r["bytes"], r["sha256"]] == expected[r["input"]]
    graphs = model.read("graphs.tsv")
    for r in graphs:
        m, free, roots, overflow, joins, peak, visits = (
            int(r[k]) for k in "m free roots overflow joins peak visits".split()
        )
        assert free + overflow == roots == peak == m - joins
        assert visits <= roots and roots * 5 >= m
        assert int(r["bands"]) <= int(r["pieces"]) <= 3 * int(r["bands"])
        assert r["accepted"] == "false" or visits == roots
    for c in HASHES:
        pair = [
            [
                {k: v for k, v in r.items() if k != "layout"}
                for r in graphs
                if r["case"] == c and r["layout"] == l
            ]
            for l in "DJ"
        ]
        assert pair[0] == pair[1]
        for l in "DJ":
            obs = {int(r["place"]): int(r["m"]) for r in pair[0]}
            actual = {int(r["block"]): int(r["m"]) for r in model.data(l, c) if r["m"]}
            assert obs == actual
    for layout in "DJ":
        log = (DATA / f"tests-{layout}.txt").read_text().splitlines()
        extra = (DATA / f"programs-{layout}.txt").read_text()
        assert "838800784 output bytes, 932 programs accepted" in extra
        assert "test result: ok. 1 passed; 0 failed;" in extra
        results = [
            row.partition("; finished in ")[0] for row in log if row.startswith("test result:")
        ]
        assert results == [
            f"test result: ok. {n} passed; 0 failed; {ignored} ignored; 0 measured; 0 filtered out"
            for n, ignored in [(411, 7), (7, 0), (1, 0)]
        ]
        assert all(
            any(f"::{name} ... ok" in r for r in log)
            for name in (
                "extrema",
                "every_format",
                "settled_ranks_build_again_after_a_spent_walk",
                "settled_ranks_walk_short_cycles",
            )
        )
    print("Verified sizes, graph identities, both release suites and 79 public reader cases.")
    code = {(r["layout"], r["arm"], r["symbol"]): r for r in model.read("code.tsv")}
    for row in (DATA / "verify.log.txt").read_text().splitlines()[:4]:
        exe, sha = row.split()
        arm, layout = Path(exe).parents[2].name.split("-")
        assert code[layout, arm, "scan"]["binary"] == sha
    for call in map(json.loads, (DATA / "traces/calls.jsonl").read_text().splitlines()):
        arm = "timeline" if call["traced"] else "release"
        assert code[call["layout"], arm, "scan"]["binary"] == call["binary"]
    for l in "DJ":
        for sym in ["scan", "queue", "induct", "elim", "wire", "chase17", "chase18", "spell"]:
            for a, b in [("release", "timeline"), ("control", "sweep")]:
                assert code[l, a, sym]["shape"] == code[l, b, sym]["shape"] != "-"
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp)
        for f in (DATA / "profiles").glob("*.gz"):
            (out / f.stem).write_bytes(gzip.decompress(f.read_bytes()))
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            counters.extract(out)
        assert buf.getvalue() == (DATA / "counters.tsv").read_text()
        print("Reconciled four self-count profiles and verified disassembly fingerprints.")
        (out / "traces").symlink_to(DATA / "traces", target_is_directory=True)
        timing.DATA = out
        timing.analyze()
        model.main()
        bounds.main()
        critical.main()
        tables = sorted(f.name for f in out.glob("*.tsv"))
        assert len(tables) == 12, tables
        for name in tables:
            assert (out / name).read_bytes() == (DATA / name).read_bytes(), name
        print("Reproduced", ", ".join(tables))
    for r in model.read("price.tsv"):
        if r["form"] == "roots" or int(r["keep_long"]):
            assert float(r["worker_share"]) < 0.2
    print("STOP. No paid constructor or workstation request.")


if __name__ == "__main__":
    check()
