"""Verify the extracted standing A/B and read the already defined summary."""

import itertools
import json
import statistics
import subprocess
import sys
from pathlib import Path

from observe import PACKED, SINGLE

THREADS = [1, 2, 4, 8, 10, 12, 16, 20]
CORPUS = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"


def main(d):
    assert (d / "commit.txt").read_text().strip() == SINGLE
    log = (d / "console.log").read_text().splitlines()
    assert f"release commits: {PACKED} {SINGLE}" in log
    assert "431 blocks, 209700196 bytes, 0 windows failed" in log
    assert any("held spinner on (auto)" in line for line in log)
    for name in ("runs.jsonl", "env.json"):
        assert (d / name).read_bytes() == (d / "recorded" / name).read_bytes()
    m = json.loads((d / "recorded/meta.json").read_text())
    assert "i9-10900K" in m["cpu"] and (m["cpus"], m["cores"]) == (20, 10)
    assert m["files"] == {"wikidata": {"bytes": 11854933, "sha256": CORPUS}}
    assert m["threads"] == THREADS and m["rounds"] == 10 and m["ref"] == "mibz2"
    other, = [k for k, v in m["arms"].items() if v == SINGLE]
    assert other.startswith("mibz2@") and f"/build-{SINGLE}/" in other
    assert m["arms"] == {"mibz2": PACKED, other: SINGLE, "lbzip2": "lbzip2 2.5"}
    rows = [json.loads(r) for r in (d / "runs.jsonl").read_text().splitlines()]
    grid = {(x["threads"], x["round"], x["arm"]) for x in rows}
    assert len(grid) == len(rows) == 240
    assert grid == set(itertools.product(THREADS, range(10), m["arms"]))
    for x in rows:
        assert (x["termination"], x["err"], x["corpus"]) == ("success", "", "wikidata")
        assert (x["out"], x["hash"]) == (209700196, "a8830caee5c511a6")
        assert x["wall"] > 0 and x["cpu"] > 0 and x["rss_kb"] > 0
        assert bool(x.get("held_spinner")) == (x["threads"] <= 10)
    summary = subprocess.check_output(
        ["target/release/examples/ab", "summary", d / "runs.jsonl", "--ref", "mibz2"]
    )
    assert (d / "summary.txt").read_bytes() == summary
    print("T  median wall_ms, CPU_ms, peak_KiB (packed then single)  paired single/packed")
    for t in THREADS:
        report = summary.decode().split(f"### wikidata, {t} thread")[1].split("###")[0]
        contrast, = [line for line in report.splitlines() if line.startswith("| " + other)]
        wall, cpu = [s.strip() for s in contrast.split("|")[8:10]]
        print(t, end=" ")
        for arm in ("mibz2", other):
            subset = [x for x in rows if x["threads"] == t and x["arm"] == arm]
            for key in ("wall", "cpu"):
                print(f"{statistics.median(x[key] for x in subset)*1000:.2f}", end=" ")
            print(max(x["rss_kb"] for x in subset), end="  ")
        print(wall, cpu)
        if t == 10:
            lo, hi = map(float, wall.split("[")[1].rstrip("]").split(","))
            decision = "prioritise grouping" if lo > 1.150 else (
                "drop count alone" if hi < 1.150 else "unresolved"
            )
    print("primary 10 threads:", decision)
    # Accounting, descriptive only. The thread split is in coarse sampler ticks.
    print("T arm workers   mean wall_ms cpu_ms mean_runq_ms cpu/wall*   scan_ms:count")
    for t, workers in ((4, 3), (8, 6), (10, 7), (12, 8), (16, 8), (20, 8)):
        for label, arm in zip(("packed", "single"), ("mibz2", other)):
            v = [x for x in rows if x["threads"] == t and x["arm"] == arm]
            scan = []
            for x in v:
                if t <= 10:
                    assert x["cpus"] == ",".join(map(str, range(t)))
                    spin = x["held_spinner"]
                    assert spin["auto"] and spin["cpu"] == 19
                    assert spin["overlap"] == (t == 10)
                else:
                    assert x["cpus"] == "all"
                names = x["observed_threads"].split()
                assert sum(n.startswith("mibz2-") and n[-1].isdigit() for n in names) == workers
                split = dict(z.split("=") for z in x["thread_cpu"].split())
                scan.append(round(1000 * float(split["mibz2-scan"])))
            wall, cpu, wait = [statistics.mean(x[key] * 1000 for x in v)
                               for key in ("wall", "cpu", "runq_s")]
            print(t, label, workers, f"{wall:.2f} {cpu:.2f} {wait:.2f} {cpu/wall:.2f}",
                  " ".join(f"{i}:{scan.count(i)}" for i in sorted(set(scan))))
    print("* ratio of means")



if __name__ == "__main__":
    main(Path(sys.argv[1]))
