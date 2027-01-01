"""Read-only replay of this archive. Option --pinned additionally needs the git objects."""

import gzip
import pathlib
import re
import subprocess
import sys
import tempfile
from collections import Counter

from export import PRIOR, TAG
from record import WIKI, D, P, read, sha
from schedule_check import check as schedule
from traces import check as traces


def parity():
    """Validate mode coverage and compare final observer results with the interrupted run."""
    before = D / "first"
    assert sha(before / "columns.tsv") == sha(D / "columns.tsv")
    inputs = {
        name: int(n)
        for name, z, n, h in (x.split("\t") for x in (D / "inputs.tsv").read_text().splitlines())
    }
    assert len(inputs) == 9 and inputs["wikidata-x4"] == 4 * inputs["wikidata"] == 838800784
    digests = {}
    for path in (D, before):
        build = (path / "build.txt").read_text()
        calls = read(path / "calls.tsv")
        seen = set()
        for r in calls:
            k, l, m = r["case"], r["layout"], r["mode"]
            assert l in ("D", "J") and r["exe_sha256"] in build and TAG in build and PRIOR in build
            assert int(r["bytes"]) == inputs[k]
            assert digests.setdefault(k, r["digest"]) == r["digest"]
            assert (k, l, m) not in seen
            seen.add((k, l, m))
            if m == "direct":
                assert int(r["columns"]) == dict(zip(WIKI, (928, 232, 136))).get(k, 0)
            else:
                assert m in ("grow", "limited", "refuse") and k in ("text", "runs", "wikidata-h06")
            assert int(r["refused"]) == int(m in ("refuse", "limited"))
        assert len(seen) == 36
        assert all((name, l, "direct") in seen for name in inputs for l in "DJ")
    e = read(D / "parity.tsv")
    assert len(e) == 186
    assert read(before / "parity.tsv") == [
        {k: v for k, v in r.items() if k != "missing_cycles"} for r in e[:60]
    ]
    assert e[60]["case"] == "bit-3840-128" and "899803" in (before / "error.txt").read_text()
    assert len(set(r["case"] for r in e)) == 93
    for a, b in zip(e[::2], e[1::2]):
        assert a["layout"] == "D" and b == {**a, "layout": "J"}
        assert a["mode"] == "direct"
        if a["case"] == "bit-3840-128":
            assert a["missing_cycles"] == "1/899803/899971/8x21" and "BlockCrc" in a["result"]
        else:
            assert a["missing_cycles"] == "-"
    assert Counter(r["result"].split()[0] for r in e) == {"OK": 60, "ERROR": 126}
    print(
        "Observer receipts and first failure verified. 36 valid calls, 30 accepted cases and 63 errors per final layout."
    )


def loops():
    """Check compiled inner-loop accesses and agreement with structural prices."""
    # Only the published archive has a prior failed assembly extraction.
    # A new clean reproduction still checks the actual binaries in ratios.py.
    for proc in read(D / "processes.tsv"):
        assert proc["sha256"] in (D / "symbols/lookup-build.txt").read_text()
    assert sha(P / "observe.rs") in (D / "build.txt").read_text()
    for file in ("lookup.rs", "query.rs", "geometry.rs", "diagnostic.sh", "questions.sh"):
        assert sha(P / file) in (D / "host.txt").read_text()
    for l in "DJ":
        lines = (D / f"loop-{l}.asm").read_text().splitlines()
        jumps = [(i, r.split("jne")[1].split()[0]) for i, r in enumerate(lines) if "jne " in r]
        assert len(jumps) == 2 and sum("call " in r for r in lines) == 0
        for moved, (end, start) in enumerate(jumps):
            first = next(i for i, x in enumerate(lines) if x.strip().startswith(start + ":"))
            region = "\n".join(lines[first : end + 1])
            assert "rsp" not in region and not re.search(r"\bcall\b", region)
            writes = len(re.findall(" WORD PTR", region))
            reads = len(re.findall(",DWORD PTR", region))
            assert writes == 8 and reads == 8 * (1 + moved)
            print(
                l,
                "ordinal" if moved else "direct",
                writes,
                "tag stores",
                reads,
                "32-bit reads, no stack access inside the loop",
            )
    prices = {(r["form"], r["price"]): float(r["save_ms"]) for r in read(D / "prices.tsv")}
    for r in read(D / "replay.tsv"):
        if r["shape"] == "structural":
            assert abs(float(r["gross_ms"]) - prices[r["form"], r["price"]]) < 1e-7
    print("All structurally weighted schedules agree with scalar work prices.")


def sub(tool, *args):
    """Run one archived analysis with this Python interpreter."""
    return subprocess.check_output([sys.executable, str(P / (tool + ".py")), *args])


def same(source, dest):
    """Compare exact bytes after removing any gzip transport layer."""
    if source.suffix == ".gz":
        assert gzip.decompress(source.read_bytes()) == gzip.decompress(dest.read_bytes()), dest
    else:
        assert source.read_bytes() == dest.read_bytes(), dest


def generated(temp, full):
    """Regenerate each derived receipt under a temporary directory."""
    recipes = [
        ("model", "finite", ""),
        ("price", "price", "counts.tsv prices.tsv"),
        ("ratios", "ratios", "rounds.tsv ratios.tsv orders.tsv shares.tsv"),
        ("headroom", "headroom", "headroom.tsv checks.tsv balance.tsv"),
        ("capacity", "capacity", "footprint.tsv"),
    ]
    if full:
        recipes.extend(
            [("replay", "replay", "replay.tsv"), ("service", "", "prior.tsv service.tsv.gz")]
        )
        src = temp / "observed"
        assert (D / "build.txt").read_bytes().startswith(sub("export", src))
        print(
            "Pinned release and all observed sources reproduced, including unchanged unsafe lines."
        )
    count = 0
    for tool, log, files in recipes:
        args = (
            []
            if tool == "model"
            else ([temp / "previous", temp] if tool in ("replay", "service") else [temp])
        )
        output = sub(tool, *args)
        if log:
            assert output == (D / (log + ".txt")).read_bytes(), tool
            count += 1
        else:
            print(output.decode().strip())
        for path in files.split():
            same(temp / path, D / path)
            count += 1
    print(count, "derived files reproduced. Numerical gzip inputs compared after decompression.")


def verify():
    """Run the archive checks and optionally verify pinned source dependencies."""
    assert __debug__
    if sys.flags.optimize:
        raise RuntimeError("Assertions must be enabled")
    assert sys.argv[1:] in ([], ["--pinned"])
    full = len(sys.argv) == 2
    parity()
    loops()
    traces()
    schedule()
    with tempfile.TemporaryDirectory() as temp:
        generated(pathlib.Path(temp), full)
    print("PASS", "including pinned sources" if full else "standalone")


if __name__ == "__main__":
    verify()
