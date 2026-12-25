"""Recompute every benchmark figure the film shows, from the raw runs, into fixtures/bench.json.

    python3 trace/make_bench.py            # writes the fixture
    python3 trace/make_bench.py --check    # recomputes and compares, writes nothing

The raw runs are the release's own bundles on the repository's `evidence` branch, read with
`git show` and checked against the hashes below, and the cost map's stage counters in this tree.
Nothing here measures anything. All runs were made on one Intel Core i9-10900K.

GB/s is the median over rounds of decoded bytes / that round's span / 1e9. A ratio is the geometric
mean of paired per-round ratios.
"""

import argparse
import collections
import hashlib
import io
import json
import math
import re
import statistics as st
import subprocess
import sys
import tarfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
OUT = HERE.parent / "fixtures" / "bench.json"

BUNDLES = {
    "stream": (
        "release-scaling/run-20261224T134153Z.tar.gz",
        "7a7a48d8e55f4d286cce60aa8db3035727fc64927c22eceeeeb9d0c57b232c5c",
        "BzReader::parallel over a file, v0.5.36 and v0.5.35, and lbzip2 2.5",
    ),
    "readers": (
        "release-scaling/in-memory-20261224T140039Z.tar.gz",
        "8cb424594aaea83bbc6cde335f65827493ef1b84174183c5d87eee487d81a4b6",
        "BzReader::parallel and BzReader::parallel_in_memory over the same bytes in memory, v0.5.36",
    ),
    "whole": (
        "release-scaling/decode-parallel-20261224T142615Z.tar.gz",
        "62f2a7a68173eb1c34e72ee21e63a2e50fd9e9c598ae1a485523c40773a6778e",
        "decode_parallel, v0.5.36: peak memory",
    ),
    "sizes": (
        "bench-contiguous-large-output-i9/20261223T235017Z-37026838bafb-batch-0000.tar.gz",
        "998d1c76e4e931675fc39fdfc1f4da625e940afc1ab038060e1a4f8130415a94",
        "decode_parallel by output size: v0.5.35, and commit 1deda13c4263, whose src/placed is v0.5.36's",
    ),
    "pool": (
        "par-fused-lowt-i9/run-20261224T032225Z.tar.gz",
        "1d2ba2eda9b5bbc5d04f613fa0625e209a10cf885f00fb68345c462d292f5a4c",
        "parallel_in_memory at one to four threads: v0.5.36's route against v0.5.35's",
    ),
    "touch": (
        "contended-first-touch/run-20261223T164557Z.tar.gz",
        "6239a09c05773b1be79e5d9f3012f1d150faa30447ba9a450c0d2fff4f50fed8",
        "page faults of one decode_parallel call, v0.5.35, whose route is v0.5.36's at this size",
    ),
    "first": (
        "release-scaling/run-20261119T203443Z.tar.gz",
        "06862e3e9d02a5cd3beca83eae18ce8b42ead6870462d89932437a60dc53f5a6",
        "v0.5.7, the first release with the shorter walk, and v0.5.6",
    ),
    "load": (
        "distillate-i9/run-20261218T105848Z.tar.gz",
        "b0d5f0f30f8dd99289aa3150d33950b0102e5fcbaf6e26dad0ada2fcba51d40e",
        "loads that each need the last one's answer, at random places in tables of several sizes",
    ),
}
STAGES = "research/cost-map/results/i9-stage-counters.json"
COPY = 209_700_196  # decoded bytes of one copy of the corpus
THREADS = [1, 2, 4, 8, 10]
WIDE = THREADS + [12, 16, 20]  # beyond one thread a core the readers ran on all CPUs, unpinned


def bundle(key: str) -> dict[str, bytes]:
    """Every file of a bundle, by its path inside the archive."""
    path, digest, _ = BUNDLES[key]
    raw = subprocess.run(
        ["git", "-C", str(REPO), "show", f"origin/evidence:{path}"], check=True, capture_output=True
    ).stdout
    assert hashlib.sha256(raw).hexdigest() == digest, path
    with tarfile.open(fileobj=io.BytesIO(raw)) as t:
        return {m.name: t.extractfile(m).read() for m in t.getmembers() if m.isfile()}


def runs(files: dict[str, bytes], name: str = "runs.jsonl") -> list[dict]:
    path = min((p for p in files if p.endswith("/" + name)), key=len)  # not the copy under recorded/
    return [json.loads(x) for x in files[path].decode().splitlines() if x.strip()]


def cells(rows: list[dict]) -> dict:
    g = collections.defaultdict(list)
    for r in rows:
        assert not r.get("err") and r.get("termination", "success") == "success"
        g[r["corpus"], r["threads"], r["arm"]].append(r)
    for (corpus, _, _), v in g.items():
        assert len({(r["out"], r["hash"]) for r in v}) == 1, corpus
    return g


def rate(rows: list[dict], span) -> float:
    return round(st.median(r["out"] / span(r) for r in rows) / 1e9, 4)


def ratio(new: list[dict], old: list[dict], span) -> float:
    a, b = ({r["round"]: span(r) for r in v} for v in (new, old))
    assert set(a) == set(b)
    return round(math.exp(st.fmean(math.log(a[k] / b[k]) for k in a)), 4)


def megabytes(rows: list[dict]) -> int:
    return round(st.median(r["rss_kb"] for r in rows) * 1024 / 1e6)


def pick(g: dict, corpus: str, threads: int, arm: str) -> list[dict]:
    """The rows of one arm; `name@` matches the previous release's build of it."""
    if not arm.endswith("@"):
        return g[corpus, threads, arm]
    (key,) = [k for k in g if k[:2] == (corpus, threads) and k[2].startswith(arm)]
    return g[key]


def make() -> dict:
    a = cells(runs(bundle("stream")))
    b = cells(runs(bundle("readers")))
    d = cells(runs(bundle("whole")))
    first = cells(runs(bundle("first")))

    def drained(r):  # reader built, every byte delivered and hashed; reading the file taken off
        return r["last_byte_s"] - r["read_s"]

    # The stream's one scanner thread and its workers, from the kernel's per-thread ticks
    scan, work, workers = [], [], set()
    for r in b["wikidata-x4", 10, "mibz2-mem"]:
        ticks = collections.defaultdict(list)
        for name, seconds in re.findall(r"([\w-]+)=([\d.]+)", r["thread_cpu"]):
            ticks[re.sub(r"-\d+$", "", name)].append(float(seconds))
        scan.append(sum(ticks["mibz2-scan"]))
        work.append(sum(ticks["mibz2"]))
        workers.add(len(ticks["mibz2"]))
    (crew,) = workers

    def stream_workers(threads):  # the threads named for work, beside the scanner's
        (count,) = {len(re.findall(r"\bmibz2-\d+=", r["thread_cpu"])) for r in b["wikidata-x4", threads, "mibz2-mem-lent"]}
        return count

    def pinned(threads):  # every arm of a thread count ran on the same CPUs
        (cpus,) = {r["cpus"] for (corpus, n, _), v in b.items() if (corpus, n) == ("wikidata-x4", threads) for r in v}
        return cpus != "all"

    def busy(arm):
        v = b["wikidata-x4", 10, arm]
        cpu, read, span = (st.median(map(f, v)) for f in (lambda r: r["cpu"], lambda r: r["read_s"], drained))
        return round((cpu - read) / span, 2)

    # decode_parallel by output size
    (batch,) = [v for k, v in bundle("sizes").items() if k.endswith("batch-0000.json")]
    e = collections.defaultdict(list)
    for r in json.loads(batch)["samples"]:
        copies = {"wikidata.bz2": 1, "wikidata-x4.concat": 4, "wikidata-x8.concat": 8}.get(r["file"].split("/")[-1])
        if copies and r["threads"] == 10:
            assert not r["err"]
            e[copies, r["arm"].split("@")[0]].append(dict(r, out=copies * COPY))
    sizes = []
    for copies in (1, 4, 8):
        new, old = e[copies, "fixed-whole"], e[copies, "master-whole"]
        assert len({r["hash"] for r in new + old}) == 1
        sizes.append(
            {
                "copies": copies,
                "bytes": copies * COPY,
                "before": rate(old, lambda r: r["api_s"]),
                "after": rate(new, lambda r: r["api_s"]),
                "megabytes": megabytes(new),
            }
        )

    pool = collections.defaultdict(list)
    pool4 = []
    streams = pick(a, "wikidata", 10, "mibz2"), pick(a, "wikidata", 10, "mibz2@")
    compared = {r["out"] for v in streams for r in v}
    for r in runs(bundle("pool"), "ab.jsonl"):
        if r["build"] == "default" and r["corpus"] == "wikidata":
            pool[r["placement"], r["mode"]].append(r)
            compared.add(r["out_bytes"])
        if (r["build"], r["corpus"], r["placement"], r["mode"]) == ("default", "wikidata_x4", "4c_4t", "par_fused_inmem"):
            pool4.append(r)
    (compared,) = compared
    calls = [r["result"] for r in runs(bundle("touch"), "counts.jsonl") if "result" in r]
    calls = [r for r in calls if r["mode"] == "insitu" and r["threads"] == 10]
    assert {r["len"] for r in calls} == {4 * COPY}

    probe = next(v for k, v in bundle("load").items() if k.endswith("m2/default-k1-probe.tsv")).decode().splitlines()
    clock = float(re.search(r"clock: ([\d.]+) GHz", probe[0])[1])
    load = next(dict(zip(probe[1].split("\t"), r.split("\t"))) for r in probe[2:] if r.startswith(f"{4 << 20}\t"))

    s = json.loads((REPO / STAGES).read_text())
    one, ten = s["builds"]["default"]["1t"], s["builds"]["default"]["10t_stream"]
    share = {k: v["cycle_share_pct"] for k, v in one["roles"]["all"]["stages"].items()}
    scan_ms = ten["roles"]["scanner"]["stages"]["huffman_scan"]["wall_ms_med"]

    return {
        "schema": "mibz2-film/1",
        "machine": "Intel Core i9-10900K, 10 cores",
        "bundles": {k: {"path": p, "sha256": h, "what": w} for k, (p, h, w) in BUNDLES.items()} | {"stages": {"path": STAGES, "sha256": hashlib.sha256((REPO / STAGES).read_bytes()).hexdigest(), "what": "stage counters, v0.5.33"}},
        "copy_bytes": COPY,
        "copy_compressed": 11_854_933,
        # Four copies of the corpus, bytes already in memory, blocks lent; pinned to a core each up to ten threads
        "readers": {
            "copies": 4,
            "threads": WIDE,
            "pinned": max(t for t in WIDE if pinned(t)),
            "stream": [rate(b["wikidata-x4", t, "mibz2-mem-lent"], drained) for t in WIDE],
            "stream_workers": [stream_workers(t) for t in WIDE],
            "in_memory": [rate(b["wikidata-x4", t, "mibz2-inmem-lent"], drained) for t in WIDE],
            "in_memory_read_10": rate(b["wikidata-x4", 10, "mibz2-inmem"], drained),
            "stream_megabytes": megabytes(b["wikidata-x4", 10, "mibz2-mem-lent"]),
            "in_memory_megabytes": megabytes(b["wikidata-x4", 10, "mibz2-inmem-lent"]),
            "stream_cores_busy": busy("mibz2-mem-lent"),
            "in_memory_cores_busy": busy("mibz2-inmem-lent"),
        },
        "scanner": {
            "milliseconds": round(scan_ms, 1),
            "ceiling": round(4 * COPY / (scan_ms / 1e3) / 1e9, 3),
            "workers": crew,
            "scan_cpu_s": round(st.fmean(scan), 4),
            "work_cpu_s": round(st.fmean(work), 4),
            "version": "v0.5.33",
        },
        "whole": {"threads": 10, "limit_bytes": 1 << 30, "sizes": sizes, "megabytes_x4": megabytes(d["wikidata-x4", 10, "mibz2-whole"])},
        "changed": {
            # New time over old, 0.5.36 over 0.5.35, on fewer copies than the curves above: the stream at ten
            # threads, read from a file and hashed; the pool at one to four, in memory, its blocks lent
            "copies": compared // COPY,
            "stream_10": ratio(*streams, lambda r: r["wall"]),
            "in_memory": [
                ratio(pool[f"{t}c_{t}t", "par_fused_inmem"], pool[f"{t}c_{t}t", "inmem_default"], lambda r: r["wall_s"])
                for t in (1, 2, 3, 4)
            ],
        },
        # Four copies: the pages one decode_parallel call touches first, and those its output fills
        "touch": {
            "copies": 4,
            "page_faults": round(st.median(r["minflt"] for r in calls)),
            "output_pages": -(-4 * COPY // 4096),
            "pool_page_faults": round(st.median(r["minflt"] for r in pool4)),
        },
        # One load in a 4 MiB table, a little more than a full block's, the other cores idle
        "load": {
            "bytes": int(load["bytes"]),
            "nanoseconds": float(load["ns_median"]),
            "cycles": float(load["cycles_median"]),
            "clock_ghz": clock,
        },
        # One copy, from the file, the whole process: milliseconds at 1, 2, 4, 8 and 10 threads
        "process": {
            "copies": 1,
            "threads": THREADS,
            "mibz2_ms": [round(1e3 * st.median(r["wall"] for r in a["wikidata", t, "mibz2"])) for t in THREADS],
            "lbzip2_ms": [round(1e3 * st.median(r["wall"] for r in a["wikidata", t, "lbzip2"])) for t in THREADS],
        },
        # How much faster the first release with the shorter walk was than the one before it, whole process, one copy
        "first": {
            "version": "v0.5.7",
            "before": "v0.5.6",
            "threads": WIDE[3:],
            "ratio": [
                ratio(pick(first, "wikidata", t, "mibz2@"), first["wikidata", t, "mibz2"], lambda r: r["wall"])
                for t in WIDE[3:]
            ],
        },
        "costs": {
            "version": s["source"]["decoder_version"],
            "copies": 4,
            "threads": 1,
            "cycles": one["roles"]["all"]["total_cycles"],
            "share": {
                "huffman": share["huffman_scan"],
                "mtf": share["mtf_rle2"],
                "pass1": share["pass1"],
                "induction": share["induction"],
                "wiring": share["wiring"],
                "chase": share["chase_or_walk"],
                "spelling": share["spelling"],
                "settle": round(share["rle1"] + share["crc"], 2),
                "other": round(share["fallback_bwt"] + share["other_overhead"], 2),
            },
        },
    }


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--check", action="store_true", help="compare with the fixture, write nothing")
    data = json.dumps(make(), indent=1) + "\n"
    if ap.parse_args().check:
        same = OUT.read_text() == data
        print("bench.json", "equals a fresh recomputation" if same else "DIFFERS from a fresh recomputation")
        sys.exit(not same)
    OUT.write_text(data)
    print(data)
