#!/usr/bin/env python3
"""Dry run of bench-stream-pool-gate-i9: the rule on made-up rows, the script's syntax, and one real
decode of each kind of arm (output compared) on a small two-stream input."""
import bz2, contextlib, importlib.util, io, json, os, subprocess, tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
spec = importlib.util.spec_from_file_location("gate_i9", HERE / "i9.py")
i9 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(i9)


def scored(wall=lambda build, place, t, n, arm: 0.76, held=0, drop=False, arm="pool-c5", timed=""):
    """The verdict where `arm` held `held` blocks in the exact pass, and `timed` some in a timed decode"""
    with tempfile.TemporaryDirectory() as d:
        out = Path(d)
        (out / "exact.jsonl").write_text(json.dumps(
            {"input": "wikidata-x4", "arm": arm, "note": f"Stats {{ held: {held} }}"}) + "\n")
        with (out / "rows.jsonl").open("w") as o:
            for build, place, t, n, arms in i9.grid():
                for i in range(i9.ROUNDS):
                    for a in arms:
                        if drop and (i, a, n) == (3, "mem", "random"):
                            continue
                        w = 0.1 * (1 if a == "serial" else wall(build, place, t, n, a)) * (1 + 0.002 * ((i * 7 + len(a)) % 5))
                        print(json.dumps({"build": build, "place": place, "threads": t, "input": n, "round": i, "arm": a,
                                          "wall": w, "cpu": w * 9, "rss": 1000, "bytes": 1,
                                          "note": f"Stats {{ held: {int(a == timed)} }}"}), file=o)
        with contextlib.redirect_stdout(io.StringIO()):
            i9.score(out)
        return (out / "outcome.txt").read_text().strip().removeprefix("VERDICT ")


def text(**at):
    """Text at the cap's ratio (`c6=...`), everything else at 0.76"""
    return lambda b, p, t, n, a: at.get(a.rsplit("-", 1)[-1], 0.76) if n == "text-x8" else 0.76


ALL = "ADMIT all_10:c{0},pinned_10:c{0},all_8:c{0},all_20:c{0},pinned_6:c5,all_4:w5"
assert scored() == ALL.format(6)
assert scored(text(c6=1.2)) == ALL.format(5)
assert scored(text(c6=1.2, c5=1.2)) == ALL.format(7).replace("pinned_6:c5", "pinned_6:c4")
assert scored(text(c6=1.2, c5=1.2, c7=1.2)) == "ADMIT pinned_6:c4,all_4:w5"
assert scored(text(c6=1.04)) == ALL.format(6), "a small text loss beside a large gain"
assert scored(lambda b, p, t, n, a: (1.04 if n == "text-x8" else 0.93)) == "NONE", "too small a gain for it"
assert scored(lambda b, p, t, n, a: 0.96) == "NONE"
assert scored(lambda b, p, t, n, a: 1.2 if (b, n) == ("jcc32", "pattern") and a != "pool-c7" else 0.76) == ALL.format(7)
assert scored(lambda b, p, t, n, a: 1.1 if (p, t, n) == ("all", 8, "random") else 0.76) == ALL.format(6).replace("all_8:c6,", "")
assert scored(lambda b, p, t, n, a: 0.97 if (b, n) == ("jcc32", "distinct-1200") else 0.76) == "ADMIT pinned_6:c5,all_4:w5"
assert scored(text(c6=1.2), held=3) == ALL.format(7).replace("pinned_6:c5", "pinned_6:c4"), "a cap that held is refused at 6 too"
assert scored(held=3, arm="pool-c4") == ALL.format(6), "a cap nobody needed"
assert scored(text(c5=1.2), held=3, arm="pool-c4") == ALL.format(6).replace(",pinned_6:c5", "")
assert scored(timed="pool-c6") == ALL.format(5), "held in a timed decode"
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
    arms = ("serial", "pool", "pool-c1", "pool-w5", "pool-w3-c2", "mem", "mem-c1")
    got = {(r["bytes"], r["crc"]) for r in (i9.first.decode(exe, a, str(f), 3, check=True) for a in arms)}
    assert len(got) == 1 and got.pop()[0] == len(data) + 99_999, got
print("bench-stream-pool-gate-i9: valid")
