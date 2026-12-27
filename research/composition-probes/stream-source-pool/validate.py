#!/usr/bin/env python3
"""Dry run of bench-stream-source-pool-i9: the scorer's verdicts on made-up rows, the runner's
syntax, and one real decode of each arm (output compared) on a small two-stream input."""
import bz2, contextlib, io, json, os, subprocess, tempfile
from pathlib import Path
import i9

ROOT = Path(__file__).resolve().parents[3]


def scored(pool, jcc=None, guard=1.0, drop=False):
    """The verdict where the pool takes `pool` of serial's wall on the primaries"""
    with tempfile.TemporaryDirectory() as d:
        out = Path(d)
        with (out / "rows.jsonl").open("w") as o:
            for build, place, t, names, arms in i9.CELLS:
                for n in names:
                    for i in range(i9.ROUNDS):
                        for a in arms:
                            r = (guard if n in i9.GUARDS else jcc if jcc and build == "jcc32" else pool) if a == "pool" else 1.0
                            if drop and i == 3 and a == "pool" and n == "zeros":
                                continue
                            w = 0.1 * r * (1 + 0.002 * ((i * 7 + len(a)) % 5))
                            print(json.dumps({"build": build, "place": place, "threads": t, "input": n, "round": i,
                                              "arm": a, "wall": w, "cpu": w * 9, "rss": 1000, "bytes": 1}), file=o)
        with contextlib.redirect_stdout(io.StringIO()):
            i9.score(out)
        return (out / "outcome.txt").read_text().strip()


assert scored(0.75) == "VERDICT KEEP"
assert scored(0.95) == "VERDICT PARTIAL"
assert scored(0.75, jcc=0.95) == "VERDICT PARTIAL"
assert scored(1.05) == "VERDICT STOP"
assert scored(0.75, guard=1.2).startswith("VERDICT GUARD text-x8,random")
try:
    scored(0.75, drop=True)
    raise AssertionError("an incomplete grid was scored")
except SystemExit as e:
    assert "incomplete" in str(e)
subprocess.run(["bash", "-n", str(Path(__file__).with_name("run.sh"))], check=True)
subprocess.run(["cargo", "build", "-q", "--features", "stream-pool", "--example", "stream_pool"], cwd=ROOT, check=True)
target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
exe = str((ROOT / target) / "debug/examples/stream_pool")
data = b"".join(b"%d %d\n" % (i, i * 2654435761 % 977) for i in range(40_000))
with tempfile.TemporaryDirectory() as d:
    f = Path(d) / "x.bz2"
    f.write_bytes(bz2.compress(data, 1) + bz2.compress(data[:99_999], 2))
    got = {(r["bytes"], r["crc"]) for r in (i9.decode(exe, a, str(f), 3, check=True) for a in ("serial", "pool", "mem"))}
    assert len(got) == 1 and got.pop()[0] == len(data) + 99_999, got
print("bench-stream-source-pool-i9: valid")
