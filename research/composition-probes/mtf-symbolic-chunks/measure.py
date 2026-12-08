#!/usr/bin/env python3
"""Paid single-process Python reference diagnostic, not native decoder timing."""

import hashlib
import json
import platform
import random
import statistics
import time
import tracemalloc
from pathlib import Path

from probe import chunked, encode_runs, plan, scalar


def main():
    rng = random.Random(20261202)
    length = 16384
    alphabet = list(range(256))
    families = {
        "one_run": bytes([0]) * length,
        "alternating": bytes([0, 1]) * (length // 2),
        "eight_symbols": bytes(rng.randrange(8) for _ in range(length)),
        "uniform_256": bytes(rng.randrange(256) for _ in range(length)),
    }
    rows = []
    summaries = []
    for name, values in families.items():
        symbols = encode_runs(values, alphabet)
        packets, _ = plan(symbols, 257, length)
        for chunk_size in (256, 2048):
            functions = {
                "scalar": lambda: scalar(symbols, alphabet, length),
                "dense": lambda: chunked(symbols, alphabet, length, chunk_size, "dense"),
                "spans": lambda: chunked(symbols, alphabet, length, chunk_size, "spans"),
            }
            expected = scalar(symbols, alphabet, length)
            assert expected[0] == values
            times = {arm: [] for arm in functions}
            for round_no in range(7):
                order = list(functions)
                if round_no % 2:
                    order.reverse()
                for arm in order:
                    start = time.process_time_ns()
                    actual = functions[arm]()
                    elapsed = time.process_time_ns() - start
                    assert actual == expected
                    times[arm].append(elapsed)
                    rows.append({"family": name, "chunk_packets": chunk_size,
                                 "round": round_no, "arm": arm, "cpu_ns": elapsed})
            peaks = {}
            for arm, function in functions.items():
                tracemalloc.start()
                actual = function()
                _, peaks[arm] = tracemalloc.get_traced_memory()
                tracemalloc.stop()
                assert actual == expected
            medians = {arm: statistics.median(values) for arm, values in times.items()}
            chunks = (len(packets) + chunk_size - 1) // chunk_size
            summaries.append({
                "family": name, "chunk_packets": chunk_size,
                "output_bytes": length, "input_symbols": len(symbols),
                "packets": len(packets), "chunks": chunks,
                "prefix_index_operations": 256 * chunks,
                "histogram_remap_operations": 256 * chunks,
                "dense_extra_mapped_bytes": length,
                "spans_mapped_descriptors": len(packets),
                "median_cpu_ns": medians,
                "median_ratio_to_scalar": {arm: medians[arm] / medians["scalar"]
                                           for arm in functions},
                "python_traced_peak_bytes": peaks,
                "input_sha256": hashlib.sha256(values).hexdigest(),
                "symbols_sha256": hashlib.sha256(
                    b"".join(symbol.to_bytes(2, "little") for symbol in symbols)
                ).hexdigest(),
            })
    print(json.dumps({
        "scope": "Python reference, synthetic MTF inputs; no native decoder price",
        "python": platform.python_version(), "machine": platform.machine(),
        "seed": 20261202, "rounds": 7, "failures": 0,
        "source_sha256": {name: hashlib.sha256(Path(name).read_bytes()).hexdigest()
                          for name in ("probe.py", "measure.py")},
        "summaries": summaries, "raw": rows,
    }, indent=2))


if __name__ == "__main__":
    main()
