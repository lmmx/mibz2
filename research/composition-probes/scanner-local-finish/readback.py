"""Verify a standing C5 bundle, then apply the decision in #3132 to the exact pair."""

import itertools
import json
from pathlib import Path
import statistics
import subprocess
import sys

HERE = "02bce1e975a90faf16a4a0c005bfd12471731169"
SEND = "cc69c4afac663bc5ae96c1f4bb55b7b54c76d2cf"
WIDTHS = [1, 2, 4, 8, 10, 12, 16, 20]
WIKI = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"


def validate(root, ab, new, old):
    assert (root / "commit.txt").read_text().strip() == new
    console = (root / "console.log").read_text().splitlines()
    assert f"release commits: {new} {old}" in console
    assert "431 blocks, 209700196 bytes, 0 windows failed" in console
    assert any("held spinner on (auto)" in s for s in console)
    for name in ("runs.jsonl", "env.json"):
        assert (root / name).read_bytes() == (root / "recorded" / name).read_bytes()
    meta = json.loads((root / "recorded/meta.json").read_text())
    assert (meta["cpus"], meta["cores"]) == (20, 10) and "i9-10900K" in meta["cpu"]
    assert meta["files"] == {"wikidata": {"bytes": 11854933, "sha256": WIKI}}
    assert meta["ref"] == "mibz2" and meta["threads"] == WIDTHS and meta["rounds"] == 10
    other, = [a for a, pin in meta["arms"].items() if pin == old]
    assert other.startswith("mibz2@") and f"/build-{old}/" in other
    assert meta["arms"] == {"mibz2": new, other: old, "lbzip2": "lbzip2 2.5"}
    path = root / "runs.jsonl"
    rows = [json.loads(s) for s in path.read_text().splitlines()]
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
        if t == 10 and r["arm"] != "lbzip2":
            assert r["cpus"] == r["held_spinner"]["decoder_cpus"] == ",".join(map(str, range(10)))
            obs = set(r["observed_threads"].split())
            workers = {s for s in obs if s.startswith("mibz2-") and s[-1].isdigit()}
            assert workers == {f"mibz2-{i}" for i in range(7)}
            assert {"mibz2-scan", "mibz2-read"} <= obs
    summary = subprocess.check_output([ab, "summary", path, "--ref", "mibz2"])
    assert (root / "summary.txt").read_bytes() == summary
    return summary.decode(), rows, other


def verdict(wall):
    lo, hi = map(float, wall.split("[")[1].rstrip("]").split(","))
    if lo > 1.025:
        return "supports a separate service opportunity"
    if hi < 1.025:
        return "rejects a material benefit here"
    return "unresolved"


def read(root, ab):
    summary, rows, other = validate(root, ab, HERE, SEND)
    print("T  median ms wall CPU peak RSS_KiB (Here then Send)  paired wall CPU (Send / Here)")
    for t in WIDTHS:
        cell = summary.split(f"### wikidata, {t} thread")[1].split("###")[0]
        line, = [s for s in cell.splitlines() if s.startswith("| " + other)]
        wall, cpu = [c.strip() for c in line.split("|")[8:10]]
        print(t, end=" ")
        for arm in ("mibz2", other):
            part = [r for r in rows if (r["threads"], r["arm"]) == (t, arm)]
            for k in ("wall", "cpu"):
                print(f"{1000 * statistics.median(r[k] for r in part):.2f}", end=" ")
            print(max(r["rss_kb"] for r in part), end="  ")
        print(wall, cpu)
        if t == 10:
            print("primary 10 requested:", verdict(wall))
            print("primary spinner CPU, sibling overlap",
                  sorted({(s["cpu"], s["overlap"]) for r in rows if r["threads"] == t
                          and r["arm"] != "lbzip2" for s in [r["held_spinner"]]}))


if __name__ == "__main__":
    assert __debug__, "Assertions required"
    read(Path(sys.argv[1]), sys.argv[2])
