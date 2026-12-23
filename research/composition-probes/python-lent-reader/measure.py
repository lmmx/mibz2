"""Paired fresh-process measurements. See README.md for the frozen scope."""

import bz2
import hashlib
import io
import json
import math
import os
import platform
import resource
import statistics
import subprocess
import sys
import time
from pathlib import Path

import _lent
import mibz2

HERE = Path(__file__).resolve()
ROOT = HERE.parents[3]
INPUTS = {
    "wikidata": (
        "corpora/wikidata.bz2",
        "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915",
        209_700_196,
    ),
    "text": (
        "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
        "ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed",
        7_937_675,
    ),
}
ARMS = ("file", "blocks", "lent", "decompress", "exact")
THREADS = (1, 4)
ROUNDS = 7


def sha(data):
    """Return the hexadecimal SHA-256 digest."""
    return hashlib.sha256(data).hexdigest()


def source(name):
    """Read the registered input, refusing any digest mismatch."""
    path, digest, size = INPUTS[name]
    data = (ROOT / path).read_bytes()
    if sha(data) != digest:
        raise ValueError(f"{name} input differs")
    return data, size


def emit(item):
    """Append one complete record to standard output."""
    print(json.dumps(item, sort_keys=True), flush=True)


def verify():
    """Compare all bytes outside timing, including per-block boundaries and EOF."""
    for name in INPUTS:
        data, size = source(name)
        expected = bz2.decompress(data)
        if len(expected) != size:
            raise ValueError("reference length differs")
        for threads in THREADS:
            if mibz2.decompress(data, threads) != expected:
                raise ValueError("decompress differs")
            if _lent.decompress_exact(data, size, threads) != expected:
                raise ValueError("known size differs")
            if _lent.drain_lent(data, threads) != size:
                raise ValueError("native reader length differs")
            with mibz2.BZ2Reader(io.BytesIO(data), threads) as file:
                with _lent.Blocks(data, threads) as blocks:
                    at = 0
                    for block in blocks:
                        if block != file.read(sys.maxsize):
                            raise ValueError(f"chunk differs at byte {at}")
                        if block != expected[at : at + len(block)]:
                            raise ValueError(f"reference differs at byte {at}")
                        at += len(block)
                    if (
                        at != size
                        or file.read(sys.maxsize)
                        or not (file.verified and blocks.verified)
                    ):
                        raise ValueError("reader EOF differs")
            emit(dict(corpus=name, threads=threads, output_size=size, output_sha256=sha(expected)))


def sample(arm, name, threads):
    """Time one API call or a full streaming drain with compressed input resident."""
    data, size = source(name)
    out = None
    w0 = time.perf_counter_ns()
    c0 = time.process_time_ns()
    if arm == "blocks":
        blocks = _lent.Blocks(data, threads)
        n = 0
        for block in blocks:
            n += len(block)
        if not blocks.verified:
            raise ValueError("unverified block reader")
    elif arm == "file":
        with mibz2.BZ2Reader(io.BytesIO(data), threads) as file:
            n = 0
            while block := file.read(sys.maxsize):
                n += len(block)
            if not file.verified:
                raise ValueError("unverified file reader")
    elif arm == "lent":
        n = _lent.drain_lent(data, threads)
    elif arm == "decompress":
        out = mibz2.decompress(data, threads)
    elif arm == "exact":
        out = _lent.decompress_exact(data, size, threads)
    else:
        raise ValueError(arm)
    cpu = time.process_time_ns() - c0
    wall = time.perf_counter_ns() - w0
    rss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    if out is not None:
        n = len(out)
    if n != size:
        raise ValueError(f"output length {n}, expected {size}")
    emit(
        dict(
            arm=arm,
            corpus=name,
            threads=threads,
            output_size=n,
            wall_ns=wall,
            cpu_ns=cpu,
            peak_kib=rss,
            digest=sha(out) if out is not None else None,
        )
    )


def run(manifest):
    """Rotate fresh-process calls in paired rounds on each input and thread count."""
    verified = {(r["corpus"], r["threads"]): r["output_sha256"] for r in records(manifest)}
    emit(
        dict(
            python=sys.version,
            host=platform.platform(),
            affinity=sorted(os.sched_getaffinity(0)),
            compiler=subprocess.check_output(["rustc", "-V"], text=True).strip(),
            commit=subprocess.check_output(
                ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
            ).strip(),
            modules={m.__name__: sha(Path(m.__file__).read_bytes()) for m in (_lent, mibz2._mibz2)},
            inputs=INPUTS,
            rounds=ROUNDS,
        )
    )
    for name in INPUTS:
        for threads in THREADS:
            for r in range(ROUNDS):
                offset = r % len(ARMS)
                order = ARMS[offset:] + ARMS[:offset]
                if r % 2:
                    order = order[::-1]
                for pos, arm in enumerate(order):
                    cmd = [sys.executable, HERE, "sample", arm, name, str(threads)]
                    row = json.loads(subprocess.check_output(cmd, text=True))
                    if row["digest"] and row["digest"] != verified[name, threads]:
                        raise ValueError(f"{name} {threads} {arm} differs")
                    emit(dict(row, position=pos, round=r))


def records(path):
    """Read a complete sequence of JSON lines."""
    return [json.loads(s) for s in Path(path).read_text().splitlines()]


def summary(path):
    """Score the full paired grid and reject missing or duplicate cells."""
    meta, *rows = records(path)
    cells = {(r["corpus"], r["threads"], r["round"], r["arm"]): r for r in rows}
    if len(cells) != len(rows) or len(cells) != ROUNDS * len(THREADS) * len(ARMS) * len(INPUTS):
        raise ValueError("incomplete or duplicated grid")
    for name in INPUTS:
        for threads in THREADS:
            for arm, control in (("blocks", "file"), ("blocks", "lent"), ("exact", "decompress")):

                def series(a, key):
                    return [cells[name, threads, r, a][key] for r in range(ROUNDS)]

                def ratio(key):
                    logs = [math.log(x / y) for x, y in zip(series(arm, key), series(control, key))]
                    mean = statistics.mean(logs)
                    margin = 2.446912 * statistics.stdev(logs) / math.sqrt(ROUNDS)  # t(6)
                    return [round(math.exp(x), 4) for x in (mean, mean - margin, mean + margin)]

                emit(
                    dict(
                        arm=arm,
                        control=control,
                        corpus=name,
                        threads=threads,
                        wall=ratio("wall_ns"),
                        cpu=ratio("cpu_ns"),
                        median_ms=[
                            round(statistics.median(series(a, "wall_ns")) / 1e6, 2)
                            for a in (control, arm)
                        ],
                        median_mib=[
                            round(statistics.median(series(a, "peak_kib")) / 1024, 2)
                            for a in (control, arm)
                        ],
                    )
                )


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["verify"]:
            verify()
        case ["sample", arm, name, threads]:
            sample(arm, name, int(threads))
        case ["run", manifest]:
            run(manifest)
        case ["summary", path]:
            summary(path)
        case _:
            raise SystemExit("verify | run VERIFIED.jsonl | summary ROWS.jsonl")
