"""Bounded exhaustive, seeded, and adversarial validation of MTF summaries."""
import hashlib
import itertools
import json
import random
import time

from mtf_chunks import (
    consume, decode, decode_twopass, partition, prefix_permutations, recover_permutation, scalar, summarize,
)


def main():
    started = time.process_time()
    exhaustive = 0
    digest = hashlib.sha256()
    for q, max_size in [(1, 6), (2, 5), (3, 4)]:
        for size in range(max_size + 1):
            for symbols in itertools.product(range(q + 2), repeat=size):
                for alphabet in itertools.permutations([7, 83, 241][:q]):
                    for maximum in [0, 1, 3, 32]:
                        expected = scalar(symbols, alphabet, maximum)
                        for target in [1, 2, 4]:
                            actual = decode(symbols, alphabet, maximum, target)
                            assert actual == expected, (symbols, alphabet, maximum, target)
                            assert decode_twopass(symbols, alphabet, maximum, target) == expected
                            exhaustive += 1
                    digest.update(bytes(symbols))

    rng = random.Random(0x4D5446)
    seeded = 0
    recovered = 0
    shuffled = 0
    for case in range(4000):
        q = rng.choice([1, 2, 16, 64, 256])
        alphabet = rng.sample(range(256), q)
        symbols = [rng.randrange(q + 1) for _ in range(rng.randrange(300))]
        if case % 3:
            symbols += [q + 1] + [rng.randrange(q + 2) for _ in range(10)]
        maximum = rng.choice([0, 17, 256, 10000])
        expected = scalar(symbols, alphabet, maximum)
        for target in [1, 7, 32, 257]:
            assert decode(symbols, alphabet, maximum, target) == expected
            assert decode_twopass(symbols, alphabet, maximum, target) == expected
            seeded += 1
            parts = partition(symbols, q, target)
            order = list(range(len(parts)))
            rng.shuffle(order)
            chunks = [None] * len(parts)
            for i in order:
                chunks[i] = summarize(parts[i], q)
                assert recover_permutation(chunks[i].events, q) == chunks[i].permutation
                recovered += 1
            assert consume(chunks, alphabet, maximum) == expected
            shuffled += 1
            prefixes, final = prefix_permutations(chunks, q)
            incoming = tuple(range(q))
            for prefix, chunk in zip(prefixes, chunks):
                assert prefix == incoming
                incoming = tuple(incoming[i] for i in chunk.permutation)
            assert final == incoming

    fixtures = [
        ([0, 2, 3], [11, 77], 20, "run-before-literal seam"),
        ([1, 0, 1, 2, 3], [11, 77], 20, "multidigit run seam"),
        ([0, 0], [11, 77], 0, "unterminated run discarded"),
        ([3, 0, 0, 2], [11, 77], 0, "post-EOB ignored"),
        ([0] * 22 + [2], [11], 0, "run-weight before flush-cap"),
        ([2, 2] + [0] * 22 + [3], [11, 77], 1, "cap before later run-weight"),
        ([2, 0, 3], [11, 77], 1, "whole run cap before EOB"),
        ([2] + [1] * 20 + [3], [11, 77], 5, "large valid run cap"),
        ([256, 1, 0, 257], list(range(256)), 4, "largest literal and EOB"),
        ([], list(range(256)), 0, "empty symbol sequence"),
    ]
    adversarial = 0
    errors = []
    for symbols, alphabet, maximum, name in fixtures:
        expected = scalar(symbols, alphabet, maximum)
        for target in range(1, 26):
            assert decode(symbols, alphabet, maximum, target) == expected, name
            assert decode_twopass(symbols, alphabet, maximum, target) == expected
            adversarial += 1
        errors.append({"fixture": name, "error": expected[2]})

    # A naive split after a run digit loses the pending run. Preserve the witness.
    symbols = [0, 2, 3]
    naive = consume([summarize([0], 2), summarize([2, 3], 2)], [11, 77], 20)
    exact = scalar(symbols, [11, 77], 20)
    assert naive[0] == bytes([77]) and exact[0] == bytes([11, 77])

    # The full-list summary and incoming maps agree for every small permutation;
    # composition associativity is tested independently of output consumption.
    associativity = 0
    for q in range(1, 5):
        perms = list(itertools.permutations(range(q)))
        for a in perms:
            for b in perms:
                for c in perms:
                    ab = tuple(a[x] for x in b)
                    bc = tuple(b[x] for x in c)
                    assert tuple(ab[x] for x in c) == tuple(a[x] for x in bc)
                    associativity += 1
    summary = {
        "exhaustive_decode_comparisons": exhaustive,
        "seeded_decode_comparisons": seeded,
        "adversarial_decode_comparisons": adversarial,
        "permutation_associativity_triples": associativity,
        "recovered_permutation_checks": recovered,
        "shuffled_chunk_schedule_checks": shuffled,
        "two_pass_decode_comparisons": exhaustive + seeded + adversarial,
        "failures": 0,
        "seed": "0x4d5446",
        "exhaustive_symbol_sha256": digest.hexdigest(),
        "diagnostic_cpu_seconds": time.process_time() - started,
        "errors": errors,
        "naive_seam_counterexample": {"symbols": symbols, "naive": list(naive[0]), "correct": list(exact[0])},
    }
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
