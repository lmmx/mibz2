#!/usr/bin/env python3
"""Finite differential checks and structural cost witnesses; no speed verdict."""

import hashlib
import itertools
import json
import platform
import random
import resource
import sys
import time
import tracemalloc
from dataclasses import asdict
from pathlib import Path

from paths import Band, BudgetWalker, Domain, Paths, from_rows, reference


def domain_of(coords, ambient):
    components = []
    for x in coords:
        if components and components[-1][1] == x:
            components[-1] = (components[-1][0], x + 1)
        else:
            components.append((x, x + 1))
    return Domain(ambient, components)


def dense_walk(permutation, labels, start, steps):
    row, output, events = start, bytearray(), []
    for _ in range(steps):
        target = permutation[row]
        output.extend(labels[row])
        events.append((target - row, labels[row]))
        row = target
    return row, bytes(output), events


def check_case(coords, destinations, labels, anchors, totals):
    p, alphabet = dict(zip(coords, destinations)), dict(zip(coords, labels))
    arena = Paths()
    domain, kept = domain_of(coords, coords[-1] + 1), domain_of(anchors, coords[-1] + 1)
    bands = from_rows(coords, destinations, labels, arena)
    returned, _ = reference.first_return(bands, domain, kept, arena)
    walker = BudgetWalker(returned, kept, arena)
    for band in returned:
        path, node = band.word, arena.node(band.word)
        for x in range(band.lo, band.hi):
            full = dense_walk(p, alphabet, x, node.steps)
            assert (full[0], full[1]) == (x + band.delta, arena.expand(path))
            assert list(arena.events(path)) == full[2]
            for k in range(node.steps + 1):
                a, b, counts = arena.split(path, k)
                prefix = dense_walk(p, alphabet, x, k)
                suffix = dense_walk(p, alphabet, prefix[0], node.steps - k)
                assert arena.node(a).steps == k
                assert arena.node(b).steps == node.steps - k
                assert x + arena.node(a).delta == prefix[0]
                assert prefix[0] + arena.node(b).delta == full[0]
                assert (arena.expand(a), arena.expand(b)) == (prefix[1], suffix[1])
                assert list(arena.events(a)) + list(arena.events(b)) == full[2]
                assert arena.expand(arena.concat(a, b)) == full[1]
                assert counts.descended <= node.height
                assert counts.concat_calls <= counts.descended
                assert counts.new_paths <= counts.concat_calls
                assert counts.new_words <= counts.new_paths
                totals["cuts"] += 1
    for x in anchors:
        for k in range(2 * len(coords) + 1):
            row, output, counts = walker.walk(x, k)
            expected = dense_walk(p, alphabet, x, k)
            assert (row, arena.expand(output)) == expected[:2]
            assert arena.node(output).steps == k
            assert list(arena.events(output)) == expected[2]
            assert counts["lookups"] <= k
            totals["budget_queries"] += 1
    totals["cases"] += 1


def exhaustive():
    totals = dict(cases=0, cuts=0, budget_queries=0)
    for n in range(1, 6):
        coords = list(range(n))
        labels = [b"" if x % 3 == 0 else bytes([x, 255 - x]) for x in coords]
        for permutation in itertools.permutations(coords):
            for mask in range(1, 1 << n):
                anchors = [x for x in coords if mask & (1 << x)]
                check_case(coords, permutation, labels, anchors, totals)
    return totals


def sparse_cases():
    rng = random.Random(20261202)
    totals = dict(cases=0, cuts=0, budget_queries=0)
    for _ in range(500):
        n = rng.randint(1, 40)
        coords = sorted(rng.sample(range(4 * n), n))
        permutation = rng.sample(coords, n)
        labels = [bytes(rng.randrange(256) for _ in range(rng.randrange(4))) for _ in coords]
        anchors = sorted(rng.sample(coords, rng.randint(1, n)))
        check_case(coords, permutation, labels, anchors, totals)
    return totals


def information_loss():
    results = []
    for permutation, labels in [([1, 2, 0], [b"a", b"b", b"c"]),
                                ([2, 0, 1], [b"a", b"c", b"b"])]:
        paths = Paths()
        bands = from_rows(range(3), permutation, labels, paths)
        returned, _ = reference.first_return(bands, Domain(3, [(0, 3)]),
                                              Domain(3, [(0, 1)]), paths)
        path = returned[0].word
        prefix, _, _ = paths.split(path, 1)
        results.append({"permutation": permutation, "return_delta": paths.node(path).delta,
                        "return_steps": paths.node(path).steps,
                        "return_word": paths.expand(path).hex(),
                        "first_intermediate_row": paths.node(prefix).delta})
    assert results[0]["first_intermediate_row"] != results[1]["first_intermediate_row"]
    assert [(r["return_delta"], r["return_steps"], r["return_word"]) for r in results] == [
        (0, 3, "616263"), (0, 3, "616263")]
    # Empty emissions still represent positive steps and must never be identities.
    paths = Paths()
    empty_cycle = paths.concat(paths.leaf(1, b""), paths.leaf(-1, b""))
    left, right, _ = paths.split(empty_cycle, 1)
    assert empty_cycle != 0 and paths.node(empty_cycle).steps == 2
    assert paths.node(left).delta == 1 and paths.node(right).delta == -1
    return results


def witnesses():
    tracemalloc.start()
    paths = Paths()
    path = paths.concat(paths.concat(paths.leaf(1, b"a"), paths.leaf(1, b"b")),
                        paths.leaf(-2, b"c"))
    for _ in range(60):
        path = paths.concat(path, path)
    before_paths, before_words = len(paths.nodes), len(paths.words.nodes)
    retained_before, _ = tracemalloc.get_traced_memory()
    tracemalloc.reset_peak()
    k = paths.node(path).steps // 2 + 1
    left, right, counts = paths.split(path, k)
    retained_after, peak = tracemalloc.get_traced_memory()
    tracemalloc.stop()
    assert paths.node(path).steps == 3 * 2**60
    assert paths.node(left).steps == k and paths.node(left).delta == k % 3
    assert paths.node(right).delta == -(k % 3)
    assert paths.node(left).byte_count + paths.node(right).byte_count == 3 * 2**60
    prefix = b"".join(label for _, label in itertools.islice(paths.events(left), 31))
    suffix = b"".join(label for _, label in itertools.islice(paths.events(right), 31))
    assert prefix == (b"abc" * 11)[:31]
    assert suffix == (b"bca" * 11)[:31]
    assert counts.descended <= paths.node(path).height
    large = {"steps": paths.node(path).steps, "cut": k,
             "height": paths.node(path).height, "path_nodes_before": before_paths,
             "word_nodes_before": before_words, "counts": asdict(counts),
             "python_retained_before_bytes": retained_before,
             "python_retained_after_bytes": retained_after,
             "python_peak_during_split_bytes": peak,
             "prefix_hex": prefix.hex(), "suffix_hex": suffix.hex()}
    paths, path = Paths(), 0
    leaf = paths.leaf(0, b"x")
    for _ in range(5000):
        path = paths.concat(path, leaf)
    left, right, counts = paths.split(path, 1)
    assert paths.node(left).steps == 1 and paths.node(right).steps == 4999
    assert paths.expand(left) + paths.expand(right) == b"x" * 5000
    assert counts.descended == 4999
    return {"exponential_repeat": large,
            "skew": {"steps": 5000, "height": paths.node(path).height,
                     "counts": asdict(counts)}}


def malformed():
    p = Paths()
    leaf = p.leaf(0, b"")
    cases = [lambda: p.split(-1, 0), lambda: p.split(len(p.nodes), 0),
             lambda: p.split(True, 0), lambda: p.split(leaf, -1),
             lambda: p.split(leaf, 2), lambda: p.split(leaf, 0.5),
             lambda: p.split(leaf, True), lambda: p.concat(leaf, -1),
             lambda: p.leaf(1.2, b"a"), lambda: p.leaf(0, "a"),
             lambda: BudgetWalker([Band(0, 1, 0, 0)], Domain(1, [(0, 1)]), p),
             lambda: BudgetWalker([Band(0, 1, 0, p.leaf(1, b"a"))],
                                  Domain(1, [(0, 1)]), p)]
    walker = BudgetWalker([Band(0, 1, 0, leaf)], Domain(1, [(0, 1)]), p)
    cases += [lambda: walker.walk(1, 0), lambda: walker.walk(0, -1),
              lambda: walker.walk(0, True), lambda: walker.walk(True, 0)]
    for case in cases:
        try:
            case()
        except ValueError:
            pass
        else:
            raise AssertionError("malformed input accepted")
    return len(cases)


def main():
    start = time.process_time()
    result = {"seed": 20261202, "exhaustive": exhaustive(), "sparse": sparse_cases(),
              "information_loss": information_loss(), "structural": witnesses(),
              "invalid_rejections": malformed(), "failures": 0}
    folder = Path(__file__).resolve().parent
    files = [folder / "paths.py", folder / "check.py", folder / "INVESTIGATION.md",
             reference.SOURCE, Path(reference.__file__)]
    root = folder.parents[2]
    result["sources"] = {str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest()
                         for p in files}
    result["environment"] = {"python": sys.version, "platform": platform.platform(),
                             "cpu_seconds": time.process_time() - start,
                             "maxrss_kib_linux": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
