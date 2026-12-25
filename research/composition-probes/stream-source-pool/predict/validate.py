#!/usr/bin/env python3
"""Dry run of bench-stream-pool-predict-i9: the rule on made-up rows, the script's syntax, and one real
decode of each kind of arm (output compared) on two small inputs, one for each reader."""
import bz2, contextlib, importlib.util, io, json, os, subprocess, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
spec = importlib.util.spec_from_file_location("predict_i9", HERE / "i9.py")
i9 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(i9)


def usual(b, p, t, n, a):
    return 0.76 if n in i9.TO_POOL else 1.0


def scored(wall=usual, drop=False, lost=None):
    with tempfile.TemporaryDirectory() as d:
        out = Path(d)
        note = lambda n: f"suits the pool: {str(n in i9.TO_POOL and n != lost).lower()} Stats {{ repaired: 0, }}"
        (out / "exact.jsonl").write_text(json.dumps({"input": "text-x8", "arm": "route", "note": note("text-x8")}) + "\n")
        with (out / "rows.jsonl").open("w") as o:
            for b, p, t, n, arms in i9.gate.grid():
                for i in range(i9.ROUNDS):
                    for a in arms:
                        if drop and (i, a, n) == (3, i9.NEW, "zeros"):
                            continue
                        w = 0.1 * (1 if a == "serial" else wall(b, p, t, n, a)) * (1 + 0.002 * ((i * 7 + len(a)) % 5 - 2))
                        print(json.dumps({"build": b, "place": p, "threads": t, "input": n, "round": i, "arm": a,
                                          "wall": w, "cpu": 1, "rss": 1000, "bytes": 1, "note": note(n)}), file=o)
        with contextlib.redirect_stdout(io.StringIO()):
            i9.score(out)
        return (out / "outcome.txt").read_text().strip().removeprefix("VERDICT ")


ALL = "ADMIT all_10,pinned_10,all_8,all_20"
assert scored() == ALL
assert scored(lambda *k: 1.3 if k[4] in ("pool", i9.AGAIN) else usual(*k)) == ALL, "only `route` is judged"
assert scored(lambda *k: 1.3 if k[3] in i9.REPORTED else usual(*k)) == ALL, "reported, not judged"
assert scored(lambda *k: 1.04 if k[3] == "text-x8" else usual(*k)) == ALL, "a small text loss beside a large gain"
assert scored(lambda *k: 1.04 if k[3] == "text-x8" else 0.93) == "NONE", "too small a gain for it"
assert scored(lambda *k: 1.08 if (k[0], k[3]) == ("jcc32", "pattern") else usual(*k)) == "NONE"
assert scored(lambda *k: 0.97 if (k[0], k[3]) == ("jcc32", "distinct-1200") else usual(*k)) == "NONE"
assert scored(lambda *k: 1.1 if (k[1], k[2], k[3]) == ("all", 10, "text-x8") else usual(*k)) == "NONE", "10 unrestricted decides"
assert scored(lambda *k: 1.2 if k[2:4] == (20, "random") else usual(*k)) == ALL.replace(",all_20", "")
assert scored(lambda *k: 0.96) == "NONE"
try:
    scored(lost="distinct-1200")
    raise AssertionError("a misdirected input was scored")
except SystemExit as e:
    assert "not decoded as registered" in str(e)
try:
    scored(drop=True)
    raise AssertionError("an incomplete grid was scored")
except SystemExit as e:
    assert "incomplete" in str(e)
subprocess.run(["bash", "-n", str(HERE / "run.sh")], check=True)
subprocess.run(["cargo", "build", "-q", "--features", "stream-pool", "--example", "stream_pool"], cwd=ROOT, check=True)
exe = str(ROOT / os.environ.get("CARGO_TARGET_DIR", "target") / "debug/examples/stream_pool")
data = b"".join(b"%d %d\n" % (i, i * 2654435761 % 977) for i in range(40_000))
arms = ("serial", i9.AGAIN, "pool", i9.NEW, i9.NEW_AT_20)
with tempfile.TemporaryDirectory() as d:
    f = Path(d) / "x.bz2"
    # (a hundred lines over and over have few symbols a byte, the numbers many)
    few = b"".join(b"%d %d\n" % (i % 90 + i // 4000, i % 90) for i in range(60_000))
    for body, to_pool in ((data, "false"), (few, "true")):
        f.write_bytes(bz2.compress(body, 1) + bz2.compress(body[:99_999], 2))
        rs = {a: i9.first.decode(exe, a, str(f), 3, check=True) for a in arms}
        got = {(r["bytes"], r["crc"]) for r in rs.values()}
        assert len(got) == 1 and got.pop()[0] == len(body) + 99_999, rs
        assert f"suits the pool: {to_pool}" in rs[i9.NEW]["note"], rs[i9.NEW]
print("bench-stream-pool-predict-i9: valid")
