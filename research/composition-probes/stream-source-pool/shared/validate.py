#!/usr/bin/env python3
"""Dry run of bench-stream-shared-i9: the rule and the slow decodes' reasons on made-up rows, the
script's syntax, and one real decode of each arm (output compared) on a small input of three streams."""
import bz2, contextlib, importlib.util, io, json, os, subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
spec = importlib.util.spec_from_file_location("shared_i9", HERE / "i9.py")
i9 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(i9)
GUARD = {*i9.TEXT, "mixed", "pattern", "random", "zeros"}


def scored(wall=lambda place, t, n: 0.8, drop=False, odd=None):
    """The verdict and summary where `wall` is the new reader's over `serial`'s on the primaries, and 1 on
    a guard it gives None for; `odd` changes one decode"""
    with tempfile.TemporaryDirectory() as d:
        out = Path(d)
        with (out / "rows.jsonl").open("w") as o:
            for build, place, t, n, arms in i9.grid():
                for i in range(i9.rounds(place, n)):
                    for a in arms:
                        if drop and (place, t, n, a, i) == ("all", 12, "mixed", "api", 5):
                            continue
                        w = 1 if a == "serial" else wall(place, t, n) or (1 if n in GUARD else 0.8)
                        row = {"wall": 0.1 * w * (1 + 0.002 * ((i * 7 + len(a)) % 5 - 2)), "cpu": 1, "rss": 1000,
                               "bytes": 1, "cycles": 50, "ref-cycles": 40, "instructions": 100,
                               "clocks": 10, "alone": 9 if a == "serial" else 5}
                        if odd and (build, place, t, n, a, i) == ("default", "all", 10, "wikidata-x4", "api", 3):
                            row |= odd
                        print(json.dumps({"build": build, "place": place, "threads": t, "input": n, "round": i,
                                          "arm": a, **row}), file=o)
        with contextlib.redirect_stdout(io.StringIO()):
            i9.score(out)
        return (out / "verdict.txt").read_text().strip().removeprefix("VERDICT "), (out / "summary.txt").read_text()


none = lambda *_: None
at = lambda w, *cell: lambda *c: w if c == cell else None
assert scored(none)[0] == "ACCEPT"
for cell in ((8, "wikidata-x1"), (20, "distinct-1200"), (16, "wikidata-x4")):
    assert scored(at(0.97, "all", *cell))[0] == "REJECT", cell
for cell in ((10, "mixed"), (16, "text-x8"), (8, "text-x1"), (20, "pattern"), (10, "zeros")):
    assert scored(at(1.1, "all", *cell))[0] == "REJECT", cell
assert scored(at(1.02, "all", 12, "text-x1"))[0] == "ACCEPT"  # (a loss a third of the gain or less)
assert i9.admits([[0.93, 0.92, 0.94]], [("text-x1", [1.03, 1.01, 1.05])]) == "text-x1 1.030"
assert not i9.admits([[0.93, 0.92, 0.94]], [("text-x1", [1.03, 0.99, 1.07])])
assert "alone 0.50 against 0.90" in scored(none)[1] and "alone ? against" in scored(none, odd={"alone": None})[1]
assert "slow:" not in scored(none)[1]
for odd, kind in (({"ref-cycles": 80}, "clock"), ({"cycles": 80, "ref-cycles": 64, "instructions": 160}, "work"),
                  ({"cycles": 80, "ref-cycles": 64}, "stalls"), ({}, "waiting"), ({"cycles": None}, "not counted")):
    assert f"200 ms against 80, {kind}" in scored(none, odd={"wall": 0.2, **odd})[1], kind
try:
    scored(none, drop=True)
    raise AssertionError("an incomplete grid was scored")
except SystemExit as e:
    assert "incomplete" in str(e)
subprocess.run(["bash", "-n", str(HERE / "run.sh")], check=True)
# (the contract's runner refuses a build override: nothing run.sh exports may be one)
sys.path.insert(0, str(ROOT / "bench"))
import release_preflight
exports = "\n".join(l for l in (HERE / "run.sh").read_text().splitlines() if l.startswith("export "))
env = subprocess.run(["bash", "-c", exports + "\nenv -0"], env={"PATH": os.environ["PATH"]}, check=True, capture_output=True, text=True).stdout
assert not release_preflight._disallowed_build_env(dict(v.split("=", 1) for v in env.split("\0") if v)), exports
subprocess.run(["cargo", "build", "-q", "--example", "stream_pool"], cwd=ROOT, check=True)
exe = str(ROOT / os.environ.get("CARGO_TARGET_DIR", "target") / "debug/examples/stream_pool")
data = b"".join(b"%d %d\n" % (i, i * 2654435761 % 977) for i in range(40_000))
with tempfile.TemporaryDirectory() as d:
    f = Path(d) / "x.bz2"
    f.write_bytes(bz2.compress(b"abcdefghij" * 50_000, 1) + bz2.compress(data, 1) + bz2.compress(data[:99_999], 2))
    got = {(r["bytes"], r["crc"]) for r in (i9.first.decode(exe, a, str(f), t, check=True)
                                            for a in ("serial", "pool", "api") for t in (1, 8))}
    assert len(got) == 1 and got.pop()[0] == 500_000 + len(data) + 99_999, got
print("bench-stream-shared-i9: valid")
