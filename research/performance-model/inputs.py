"""Measured inputs from the i9 release-scaling archive (bench/release-scaling), per release and
thread count, from the run in which that release was the new arm (so a predecessor's figures
are what was known before its successor was built).

    python3 -I research/performance-model/inputs.py bench/release-scaling > research/performance-model/inputs/baseline.tsv

Per cell: medians over the run's rounds of wall and process CPU (ms), and of the per-thread
CPU the harness sampled (`thread_cpu`, 10 ms resolution): the scanner (`mibz2-scan`), the
workers (`mibz2-<n>` and team threads), and everything else (main, reader, service). Also
the workers observed by thread name and peak RSS. Machine: i9-10900K, every row.
"""

import json
import statistics
import sys
from collections import defaultdict
from pathlib import Path

THREADS = (1, 4, 8, 10, 20)


def split(thread_cpu):
    scan = work = other = 0.0
    workers = 0
    for item in (thread_cpu or "").split():
        name, _, sec = item.partition("=")
        s = float(sec)
        if name == "mibz2-scan":
            scan += s
        elif name.startswith("mibz2-") and name not in ("mibz2-read",):
            work += s
            workers += 1
        else:
            other += s
    return scan, work, other, workers


def main(root):
    print(
        "release\tthreads\trounds\twall_ms\tcpu_ms\tscan_ms\twork_ms\tother_ms\tworkers\trss_mb\tdate\tcpus"
    )
    rows = []
    for run in Path(root).iterdir():
        meta = json.loads((run / "meta.json").read_text())
        version = meta["arms"]["mibz2"]
        cells = defaultdict(list)
        for line in (run / "runs.jsonl").read_text().splitlines():
            r = json.loads(line)
            if (
                r["corpus"] != "wikidata"
                or r["arm"] != "mibz2"
                or r.get("termination", "success") != "success"
            ):
                continue
            if r["threads"] in THREADS:
                cells[r["threads"]].append(r)
        for t, rs in sorted(cells.items()):
            med = lambda xs: statistics.median(xs)
            parts = [split(r.get("thread_cpu")) for r in rs]
            rows.append(
                (
                    [int(x) for x in version.split(".")],
                    [
                        version,
                        str(t),
                        str(len(rs)),
                        f"{1e3 * med([r['wall'] for r in rs]):.1f}",
                        f"{1e3 * med([r['cpu'] for r in rs]):.1f}",
                        f"{1e3 * med([p[0] for p in parts]):.0f}",
                        f"{1e3 * med([p[1] for p in parts]):.0f}",
                        f"{1e3 * med([p[2] for p in parts]):.0f}",
                        str(max(p[3] for p in parts)),
                        f"{med([r['rss_kb'] for r in rs]) / 1024:.1f}",
                        meta["date"],
                        rs[0]["cpus"],
                    ],
                )
            )
    for _, row in sorted(rows):
        print("\t".join(row))


if __name__ == "__main__":
    main(sys.argv[1])
