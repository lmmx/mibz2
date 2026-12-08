#!/usr/bin/env python3
"""Actual Python retention and peak allocation for bounded synthetic adapters."""

import hashlib
import json
import sys
import tracemalloc
from pathlib import Path

from top3gram import construct, replay


def reachable_bytes(value):
    seen = set()

    def visit(item):
        if id(item) in seen:
            return 0
        seen.add(id(item))
        size = sys.getsizeof(item)
        if isinstance(item, dict):
            return size + sum(visit(k) + visit(v) for k, v in item.items())
        if isinstance(item, (list, tuple, set)):
            return size + sum(map(visit, item))
        if hasattr(item, "__dict__"):
            return size + visit(vars(item))
        return size

    return visit(value)


def main():
    rows = []
    for name, column, mark in [
        ("constant_1024", b"a" * 1024, 0),
        ("binary_periodic_1024", b"ab" * 512, 137),
        ("synthetic_json_column_1024", (b'{"id":12,"label":"example"}\n' * 50)[:1024], 391),
    ]:
        tracemalloc.start()
        bands, anchors, words, counts, interval = construct(column, mark)
        _, peak_construct = tracemalloc.get_traced_memory()
        tracemalloc.stop()
        tracemalloc.start()
        decoded = replay(bands, words, mark, len(column))
        _, peak_replay = tracemalloc.get_traced_memory()
        tracemalloc.stop()
        rows.append({
            "name": name, "n": len(column), "mark": mark,
            "column_sha256": hashlib.sha256(column).hexdigest(),
            "output_sha256": hashlib.sha256(decoded).hexdigest(),
            "top_interval": interval, "return_bands": len(bands),
            "retained_dag_nodes": len(words.nodes),
            "literal_payload_bytes": sum(len(node) for node in words.nodes if isinstance(node, bytes)),
            "python_representation_reachable_bytes": reachable_bytes((bands, anchors, words)),
            "python_construct_peak_allocated_bytes": peak_construct,
            "python_replay_peak_allocated_bytes": peak_replay,
            "weighted_steps": counts.weighted_steps,
            "intersections": counts.intersections,
        })
    print(json.dumps({
        "python": sys.version, "rows": rows,
        "memory_source_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
