#!/usr/bin/env python3
"""Dry run of bench-stream-dispatch-i9: the rule and the slow decodes' reasons on made-up rows, the
script's syntax, and one real decode of each arm (output compared) on a small input of three streams."""
import bz2, contextlib, importlib.util, io, json, os, subprocess, sys, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
spec = importlib.util.spec_from_file_location("dispatch_i9", HERE / "i9.py")
i9 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(i9)
GUARD = {*i9.GUARDS, "zeros"}


def scored(wall=lambda place, t, n: 0.8, drop=False, odd=None):
    """The verdict and summary where `wall` is the new reader's over `serial`'s on the primaries, and 1 on
    a guard it gives None for; `odd` changes one decode"""
    with tempfile.TemporaryDirectory() as d:
        out = Path(d)
        with (out / "rows.jsonl").open("w") as o:
            for build, place, t, n, arms in i9.grid():
                for i in range(i9.ROUNDS):
                    for a in arms:
                        if drop and (place, t, n, a, i) == ("all", 12, "mixed", "api", 5):
                            continue
                        w = 1 if a == "serial" else wall(place, t, n) or (1 if n in GUARD else 0.8)
                        row = {"wall": 0.1 * w * (1 + 0.002 * ((i * 7 + len(a)) % 5 - 2)), "cpu": 1, "rss": 1000,
                               "bytes": 1, "cycles": 50, "ref-cycles": 40, "instructions": 100}
                        if odd and (build, place, t, n, a, i) == ("default", "all", 10, "wikidata-x4", "api", 3):
                            row |= odd
                        print(json.dumps({"build": build, "place": place, "threads": t, "input": n, "round": i,
                                          "arm": a, **row}), file=o)
        with contextlib.redirect_stdout(io.StringIO()):
            i9.score(out)
        return (out / "verdict.txt").read_text().strip().removeprefix("VERDICT "), (out / "summary.txt").read_text()


none = lambda *_: None
at = lambda w, *cell: lambda *c: w if c == cell else None
assert scored(none)[0] == "ACCEPT from=8 pinned=8,10"
assert scored(at(0.97, "all", 8, "wikidata-x1"))[0] == "ACCEPT from=10 pinned=8,10"
assert scored(at(1.1, "all", 10, "mixed"))[0] == "REJECT pinned=8,10"
assert scored(at(1.1, "all", 16, "text-x8"))[0] == "REJECT pinned=8,10"
assert scored(at(0.97, "all", 20, "distinct-1200"))[0] == "REJECT pinned=8,10"
assert scored(at(1.1, "pinned", 10, "pattern"))[0] == "ACCEPT from=8 pinned=8"
assert scored(lambda p, t, n: 0.97 if p == "pinned" else None)[0] == "ACCEPT from=8 pinned=none"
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
print("bench-stream-dispatch-i9: valid")
