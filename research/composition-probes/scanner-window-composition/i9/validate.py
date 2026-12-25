#!/usr/bin/env python3
"""Dry run of bench-scanner-window-composition-i9: the scorer on made-up rows, the script's syntax,
and both programs built as the run builds them, every arm's output compared on two small inputs,
one for each reader. No timing."""

import bz2
import contextlib
import io
import json
import subprocess
import tempfile
from pathlib import Path

import i9

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]


def rows(wall):
    """A level grid, but for `wall`: {(threads, input, arm): factor}."""
    for t in i9.THREADS:
        for name in i9.INPUTS:
            for i in range(i9.ROUNDS):
                for a in i9.ARMS:
                    noise = 1 + 0.002 * ((i * 7 + len(a)) % 5 - 2)
                    pool = str(name in i9.TO_POOL).lower()
                    yield {
                        "threads": t,
                        "input": name,
                        "round": i,
                        "arm": a,
                        "wall": 0.1 * noise * wall.get((t, name, a), 1),
                        "cpu": 1.0,
                        "rss": 1000,
                        "bytes": 1,
                        "note": f"suits the pool: {pool} Stats {{ repaired: 0, }}"
                        if a.startswith("pool")
                        else "",
                    }


def reading(data):
    """The scorer's last word on `data`, or INVALID."""
    with tempfile.TemporaryDirectory() as d:
        (Path(d) / "rows.jsonl").write_text("".join(json.dumps(r) + "\n" for r in data))
        try:
            with contextlib.redirect_stdout(io.StringIO()):
                i9.score(Path(d))
        except SystemExit as e:
            return str(e).split(":")[0]
        return (Path(d) / "outcome.txt").read_text().strip().rsplit(" ", 1)[1]


both = "pool+window"
CASES = {
    "level": ({}, "10:LEVEL,8:LEVEL,20:LEVEL"),
    "a gain on one primary": ({(8, "distinct-1200", both): 0.96}, "10:LEVEL,8:GAIN,20:LEVEL"),
    "a loss on one primary": ({(20, "wikidata-x4", both): 1.03}, "10:LEVEL,8:LEVEL,20:LOSS"),
    "a loss beside a gain": (
        {(10, "wikidata-x4", both): 1.03, (10, "distinct-1200", both): 0.9},
        "10:LOSS,8:LEVEL,20:LEVEL",
    ),
    "a loss under one per cent": ({(10, "wikidata-x4", both): 1.006}, "10:LEVEL,8:LEVEL,20:LEVEL"),
    "a loss on an input not judged": ({(10, "text-x8", both): 1.1}, "10:LEVEL,8:LEVEL,20:LEVEL"),
    "the window on the scanner": (
        {(10, "wikidata-x4", "scanner+window"): 0.9},
        "10:LEVEL,8:LEVEL,20:LEVEL",
    ),
}
for name, (wall, want) in CASES.items():
    got = reading(rows(wall))
    assert got == want, f"{name}: {got}, not {want}"
good = list(rows({}))
last = good[-1]
assert last["arm"] == both
BROKEN = {
    "a missing run": good[:-1],
    "a repeated run": [*good, last],
    "a time that is not a number": [*good[:-1], {**last, "wall": float("nan")}],
    "text sent to the pool": [
        *good[:-1],
        {**last, "note": "suits the pool: true Stats { repaired: 0, }"},
    ],
    "a repaired block": [
        {**r, "note": r["note"].replace("repaired: 0", "repaired: 1")} if i == 3 else r
        for i, r in enumerate(good)
    ],
    "an unregistered thread count": [*good, {**last, "threads": 12}],
}
assert good[3]["arm"] == both and good[3]["input"] in i9.TO_POOL
for name, data in BROKEN.items():
    got = reading(data)
    assert got == "INVALID", f"{name}: {got}"

subprocess.run(["bash", "-n", str(HERE / "run.sh")], check=True)
with tempfile.TemporaryDirectory() as d:
    subprocess.run(["bash", str(HERE / "run.sh"), "build", d], cwd=ROOT, check=True)
    exes = {p: f"{d}/stream_pool-{p}" for p in ("base", "window")}
    path = Path(d) / "x.bz2"
    # (the numbers have many symbols a byte, a hundred lines over and over few)
    many = b"".join(b"%d %d\n" % (i, i * 2654435761 % 977) for i in range(40_000))
    few = b"".join(b"%d %d\n" % (i % 90 + i // 4000, i % 90) for i in range(60_000))
    for name, body in (("text-x8", many), ("wikidata-x1", few)):
        path.write_bytes(bz2.compress(body, 1) + bz2.compress(body[:99_999], 2))
        for t in (3, 20):
            got = {a: i9.decode(exes, a, str(path), t, check=True) for a in i9.ARMS}
            assert len({(r["bytes"], r["crc"]) for r in got.values()}) == 1, got
            assert got["pool"]["bytes"] == len(body) + 99_999, got
            assert all(i9.sent_right(name, a, r["note"]) for a, r in got.items()), got
print(f"bench-scanner-window-composition-i9: valid ({len(CASES) + len(BROKEN)} scorer cases)")
