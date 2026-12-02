#!/usr/bin/env python3
"""Immutable-source audit, independent cyclic-BWT guard reconstruction, no timings."""

import collections
import csv
import hashlib
import io
import itertools
import json
import pathlib
import statistics
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PIN = "bab8ae27"
PROBE = "research/permutation-constructor-probes/top3gram-flat-c32/"


def blob(path):
    """Read one file from the immutable constructor contribution."""
    return subprocess.check_output(["git", "show", f"{PIN}:{PROBE}{path}"], cwd=ROOT)


def guards():
    """Recreate the original RNG stream and eight JSON guard inputs."""
    state = 0x1111222233334444
    mask = (1 << 64) - 1

    def rng():
        nonlocal state
        x = state
        x ^= x >> 12
        x ^= (x << 25) & mask
        x ^= x >> 27
        state = x
        return (x * 0x2545F4914F6CDD1D) & mask

    # Preserve the earlier runs fixture's RNG consumption exactly.
    for _ in range(8):
        n = 0
        while n < 200000:
            rng()
            wide = rng() % 10 < 8
            width = 20 + rng() % 120 if wide else 1 + rng() % 8
            n += min(width, 200000 - n)
    words = "the quick brown fox jumps over lazy dog value claim entity property label description language reference".split()
    for _ in range(8):
        text = bytearray()
        while len(text) < 40000:
            word, number = words[rng() % len(words)], rng() % 500
            text.extend(f'{{"k":"{word}","v":{number}}}, '.encode())
        yield bytes(text[:40000])


def cyclic_bwt(text):
    """Compute cyclic BWT by prefix doubling with deterministic rotation ties."""
    n = len(text)
    rank = list(text)
    order = list(range(n))
    width = 1
    while width < n:
        order.sort(key=lambda i: (rank[i], rank[(i + width) % n], i))
        updated = [0] * n
        category = 0
        previous = None
        for i in order:
            key = rank[i], rank[(i + width) % n]
            if previous is not None and key != previous:
                category += 1
            updated[i] = category
            previous = key
        rank = updated
        width *= 2
        if category == n - 1:
            break
    return bytes(text[(i - 1) % n] for i in order), order.index(0)


def reconstruct(text, index):
    """Independently enumerate exact marked-orbit first-return words."""
    n = len(text)
    last, mark = cyclic_bwt(text)
    # Independent stable-sort FL construction, rather than the run-space trie.
    fl = sorted(range(n), key=last.__getitem__)
    first = bytes(sorted(last))
    keys = [(first[i], first[fl[i]], first[fl[fl[i]]]) for i in range(n)]
    assert keys == sorted(keys)
    lo = hi = start = 0
    for end in range(1, n + 1):
        if end == n or keys[end] != keys[start]:
            if end - start > hi - lo:
                lo, hi = start, end
            start = end
    anchors = set(range(lo, hi)) | {mark}
    edges = {}
    for anchor in sorted(anchors):
        at = anchor
        word = bytearray()
        for _ in range(n):
            word.append(first[at])
            at = fl[at]
            if at in anchors:
                break
        else:
            raise AssertionError("return traversal exceeded n")
        edges[anchor] = (at, bytes(word))
    at = mark
    output = bytearray()
    frequency = collections.Counter()
    for _ in range(len(anchors)):
        at, word = edges[at]
        output.extend(word)
        frequency[word] += 1
        if at == mark:
            break
    assert bytes(output) == text
    assert sum(frequency.values()) == len(anchors)
    runs = [len(list(group)) for _, group in itertools.groupby(last)]
    records = sum((length + 126) // 127 for length in runs)
    singleton = sum(len(word) for word, count in frequency.items() if count == 1 and len(word) > 1)
    dictionary = sum(len(word) + 8 for word in frequency) + 32
    return {
        "block": index,
        "text_sha256": hashlib.sha256(text).hexdigest(),
        "bwt_sha256": hashlib.sha256(last).hexdigest(),
        "n": n,
        "mark": mark,
        "maximal_runs": len(runs),
        "records": records,
        "record_density": records / n,
        "copied_count_gate": records * 64 >= n and records * 25 < n * 7,
        "current_count_gate": records * 64 >= n and records * 100 < n * 21,
        "interval": [lo, hi],
        "interval_density": (hi - lo) / n,
        "density_guard": (hi - lo) * 200 >= n,
        "anchors": len(anchors),
        "distinct_words": len(frequency),
        "singleton_bytes": singleton,
        "struct_bytes": len(anchors) * 4,
        "dict_bytes": dictionary,
    }


def accounting():
    """Recompute paired residual costs without retiming any implementation."""
    result = []
    for build in ("baseline", "native"):
        rows = list(
            csv.DictReader(
                io.StringIO(blob(f"data/heldout_{build}_repeats.tsv").decode()), delimiter="\t"
            )
        )
        assert len(rows) == 70
        for cache in ("WARM", "EVICT64"):
            arms = collections.defaultdict(dict)
            for row in rows:
                if row["regime"] == cache:
                    arms[row["arm"]][int(row["repeat"])] = row
            control = arms["ctrl_open_fwd_4lane"]
            candidate = arms["v2_back_trie_mlp4"]
            assert set(candidate) == set(control) == set(range(7))

            def vals(arm, field):
                return [float(arm[i][field]) for i in range(7)]

            ctrl = vals(control, "CE_ms")
            residual = []
            for i in range(7):
                row = candidate[i]
                residual.append(
                    float(row["CE_ms"])
                    - float(row["discover_ms"])
                    - float(row["table_ms"])
                    - float(control[i]["CE_ms"])
                )
            assert max(ctrl) / min(ctrl) <= 1.25
            result.append(
                {
                    "build": build,
                    "cache": cache,
                    "control_spread": max(ctrl) / min(ctrl),
                    "control_CE_median_ms": statistics.median(ctrl),
                    "candidate_C_median_ms": statistics.median(vals(candidate, "C_ms")),
                    "candidate_prop_median_ms": statistics.median(vals(candidate, "prop_ms")),
                    "candidate_CE_median_ms": statistics.median(vals(candidate, "CE_ms")),
                    "gap_after_free_discovery_and_table_ms": residual,
                    "gap_median_ms": statistics.median(residual),
                    "gap_min_ms": min(residual),
                }
            )
    return result


def main():
    """Verify source manifests and reproduce the checked-in audit result."""
    manifest = blob("data/MANIFEST.sha256").decode().splitlines()
    for line in manifest:
        expected, path = line.split(None, 1)
        assert hashlib.sha256(blob(path)).hexdigest() == expected, path
    copied = blob("src/open_core.rs").decode()
    assert "const DENSE: (usize, usize) = (7, 25);" in copied
    assert "const LAZY_DENSITY: (usize, usize) = (3, 20);" in copied
    assert "n as u64 * 3 / 10" in copied
    production = subprocess.check_output(["git", "show", "6dadb163:src/open.rs"], cwd=ROOT)
    assert b"const OPEN_BAND: (usize, usize) = (21, 100);" in production
    assert b"const OPEN_OUTRIGHT: (usize, usize) = (1, 10);" in production
    assert b"const DENSE_M_RATIO: (u64, u64) = (27, 100);" in production
    finite_cases = 0
    for n in range(1, 8):
        for values in itertools.product(b"ab", repeat=n):
            text = bytes(values)
            order = sorted(range(n), key=lambda i: (text[i:] + text[:i], i))
            expected = bytes(text[(i - 1) % n] for i in order), order.index(0)
            assert cyclic_bwt(text) == expected
            finite_cases += 1
    blocks = [reconstruct(text, i) for i, text in enumerate(guards())]
    totals = {
        key: sum(b[key] for b in blocks)
        for key in (
            "n",
            "anchors",
            "distinct_words",
            "singleton_bytes",
            "struct_bytes",
            "dict_bytes",
        )
    }
    # Immutable Rust v0/v1/v2 metadata, independently reached above.
    assert totals == {
        "n": 320000,
        "anchors": 13704,
        "distinct_words": 12351,
        "singleton_bytes": 259165,
        "struct_bytes": 54816,
        "dict_bytes": 387425,
    }, totals
    pla_path = (
        "research/permutation-product-probes/pla-band-navigation/data/baseline_q3_summary.tsv"
    )
    pla = subprocess.check_output(["git", "show", f"98be9c48:{pla_path}"], cwd=ROOT)
    assert (
        hashlib.sha256(pla).hexdigest()
        == "86e1c76c67f82a20b0862d2681fb5c8a772a7f8ccc47c5bd0595688a6f37801a"
    )
    space = []
    for row in csv.DictReader(io.StringIO(pla.decode()), delimiter="\t"):
        if row["arm"] == "move_d2_fl":
            n, r, bands, block_count, size = (
                int(row[k]) for k in ("total_n", "total_r", "total_bands", "blocks", "total_bytes")
            )
            assert size == 16 * (bands + block_count)
            alpha = bands / r
            space.append(
                {
                    "corpus": row["corpus"],
                    "rows": n,
                    "runs": r,
                    "bands": bands,
                    "blocks": block_count,
                    "bytes": size,
                    "balancing_factor": alpha,
                    "recorded_density": r / n,
                    "conditional_space_threshold": (0.25 - block_count / n) / alpha,
                }
            )
    result = {
        "source": subprocess.check_output(["git", "rev-parse", PIN], cwd=ROOT, text=True).strip(),
        "manifest_blobs_verified": len(manifest),
        "guard_blocks": blocks,
        "finite_bwt_cases": finite_cases,
        "production_source_sha256": hashlib.sha256(production).hexdigest(),
        "guard_totals": totals,
        "heldout_accounting": accounting(),
        "move_structure_space": space,
    }
    encoded = json.dumps(result, indent=2, sort_keys=True) + "\n"
    target = HERE / "summary.json"
    if "--check" in sys.argv:
        assert target.read_text() == encoded
        print(
            "PASS: 22 manifest blobs, 254 finite BWT cases, 8 independent guard reconstructions, 140 paired source rows, 4 move-space identities"
        )
    else:
        target.write_text(encoded)
        print(encoded)


if __name__ == "__main__":
    main()
