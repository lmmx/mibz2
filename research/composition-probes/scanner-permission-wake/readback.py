"""Read a verified standing release-scaling archive for the two permission arms."""

import itertools
import json
import statistics
import subprocess
import sys
from pathlib import Path

WAKE = "eee377281ae2d7b8de12caaec230106cf7ff6a89"
TAKE = "cb584ad7365414633f90d48e2f0b9651167f61ab"
WIKI = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
WIDTHS = [1, 2, 4, 8, 10, 12, 16, 20]


def reduce_archive(root, ab):
    assert (root / "commit.txt").read_text().strip() == WAKE
    console = (root / "console.log").read_text().splitlines()
    assert f"release commits: {WAKE} {TAKE}" in console
    assert "431 blocks, 209700196 bytes, 0 windows failed" in console
    assert any("held spinner on (auto)" in line for line in console)
    for name in ("env.json", "runs.jsonl"):
        assert (root / name).read_bytes() == (root / "recorded" / name).read_bytes()
    meta = json.loads((root / "recorded/meta.json").read_text())
    assert (meta["cpus"], meta["cores"]) == (20, 10) and "i9-10900K" in meta["cpu"]
    assert meta["files"] == {"wikidata": {"bytes": 11854933, "sha256": WIKI}}
    assert meta["threads"] == WIDTHS and meta["rounds"] == 10 and meta["ref"] == "mibz2"
    other, = [a for a, pin in meta["arms"].items() if pin == TAKE]
    assert other.startswith("mibz2@") and f"/build-{TAKE}/" in other
    assert meta["arms"] == {"mibz2": WAKE, other: TAKE, "lbzip2": "lbzip2 2.5"}
    path = root / "runs.jsonl"
    rows = [json.loads(r) for r in path.read_text().splitlines()]
    assert len(rows) == 240
    assert {(r["threads"], r["round"], r["arm"]) for r in rows} == set(
        itertools.product(WIDTHS, range(10), meta["arms"])
    )
    for r in rows:
        assert (r["termination"], r["err"], r["corpus"]) == ("success", "", "wikidata")
        assert (r["out"], r["hash"]) == (209700196, "a8830caee5c511a6")
        assert min(r["cpu"], r["wall"], r["rss_kb"]) > 0
        t = r["threads"]
        assert bool(r.get("held_spinner")) == (t <= 10)
        if t > 10:
            assert r["cpus"] == "all"
        if t == 20 and r["arm"] != "lbzip2":
            obs = set(r["observed_threads"].split())
            workers = {s for s in obs if s.startswith("mibz2-") and s[-1].isdigit()}
            assert workers == {f"mibz2-{i}" for i in range(8)}
    summary = subprocess.check_output([ab, "summary", path, "--ref", "mibz2"])
    assert (root / "summary.txt").read_bytes() == summary
    print("T  median wall_ms CPU_ms peak_RSS_KiB (Wake then Take)  paired wall CPU (Take / Wake)")
    for t in WIDTHS:
        cell = summary.decode().split(f"### wikidata, {t} thread")[1].split("###")[0]
        line, = [s for s in cell.splitlines() if s.startswith("| " + other)]
        wall, cpu = [c.strip() for c in line.split("|")[8:10]]
        print(t, end=" ")
        for arm in ("mibz2", other):
            part = [r for r in rows if (r["threads"], r["arm"]) == (t, arm)]
            for key in ("wall", "cpu"):
                print(f"{1000 * statistics.median(r[key] for r in part):.2f}", end=" ")
            print(max(r["rss_kb"] for r in part), end="  ")
        print(wall, cpu)
        if t == 20:
            lo, hi = map(float, wall.split("[")[1].rstrip("]").split(","))
            if lo > 1.025:
                decision = "prioritise recovery at the next operation"
            elif hi < 1.025:
                decision = "set external observation alone aside"
            else:
                decision = "unresolved"
            print("primary 20 threads:", decision)


if __name__ == "__main__":
    reduce_archive(Path(sys.argv[1]), sys.argv[2])
