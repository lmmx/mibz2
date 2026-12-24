#!/usr/bin/env python3
"""Dry run of bench-stream-pool-shape-i9: the rule on made-up rows, the script's syntax, and one real
decode of each kind of arm (output compared) on a small two-stream input."""
import bz2, contextlib, importlib.util, io, json, os, subprocess, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
spec = importlib.util.spec_from_file_location("shape_i9", HERE / "i9.py")
i9 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(i9)


def scored(wall=lambda b, p, t, n, a: 0.76, drop=False):
    with tempfile.TemporaryDirectory() as d:
        out = Path(d)
        with (out / "rows.jsonl").open("w") as o:
            for b, p, t, n, arms in i9.gate.grid():
                for i in range(i9.ROUNDS):
                    for a in arms:
                        if drop and (i, a, n) == (3, i9.NEW, "zeros"):
                            continue
                        w = 0.1 * (1 if a == "serial" else wall(b, p, t, n, a)) * (1 + 0.002 * ((i * 7 + len(a)) % 5 - 2))
                        print(json.dumps({"build": b, "place": p, "threads": t, "input": n, "round": i, "arm": a,
                                          "wall": w, "cpu": 1, "rss": 1000, "bytes": 1, "note": ""}), file=o)
        with contextlib.redirect_stdout(io.StringIO()):
            i9.score(out)
        return (out / "outcome.txt").read_text().strip().removeprefix("VERDICT ")


ALL = "ADMIT all_10,pinned_10,all_8,all_20"
assert scored() == ALL
assert scored(lambda b, p, t, n, a: 1.3 if a in i9.STEPS else 0.76) == ALL, "the steps are not judged"
assert scored(lambda b, p, t, n, a: 1.04 if n == "text-x8" else 0.76) == ALL, "a small text loss beside a large gain"
assert scored(lambda b, p, t, n, a: 1.04 if n == "text-x8" else 0.93) == "NONE", "too small a gain for it"
assert scored(lambda b, p, t, n, a: 1.08 if (b, n) == ("jcc32", "pattern") else 0.76) == ALL.replace("all_10,", "")
assert scored(lambda b, p, t, n, a: 0.97 if (b, n) == ("jcc32", "distinct-1200") else 0.76) == ALL.replace("all_10,", "")
assert scored(lambda b, p, t, n, a: 1.2 if (t, n) == (20, "random") else 0.76) == ALL.replace(",all_20", "")
assert scored(lambda b, p, t, n, a: 0.96) == "NONE"
try:
    scored(drop=True)
    raise AssertionError("an incomplete grid was scored")
except SystemExit as e:
    assert "incomplete" in str(e)
subprocess.run(["bash", "-n", str(HERE / "run.sh")], check=True)
subprocess.run(["cargo", "build", "-q", "--features", "stream-pool", "--example", "stream_pool"], cwd=ROOT, check=True)
exe = str(ROOT / os.environ.get("CARGO_TARGET_DIR", "target") / "debug/examples/stream_pool")
data = b"".join(b"%d %d\n" % (i, i * 2654435761 % 977) for i in range(40_000))
with tempfile.TemporaryDirectory() as d:
    f = Path(d) / "x.bz2"
    f.write_bytes(bz2.compress(data, 1) + bz2.compress(data[:99_999], 2))
    arms = ("serial", *i9.STEPS, i9.NEW, i9.NEW_AT_20, "pool-c1tsf")
    got = {(r["bytes"], r["crc"]) for r in (i9.first.decode(exe, a, str(f), 3, check=True) for a in arms)}
    assert len(got) == 1 and got.pop()[0] == len(data) + 99_999, got
print("bench-stream-pool-shape-i9: valid")
