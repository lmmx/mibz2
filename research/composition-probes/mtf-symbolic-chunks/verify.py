#!/usr/bin/env python3
"""Bounded differential and algebraic checks; writes deterministic JSON."""

import hashlib
import itertools
import json
import random
from pathlib import Path

from probe import DecodeError, chunked, compose, encode_runs, plan, scalar, summarize


def result(call):
    try:
        return ("ok", call())
    except DecodeError as error:
        return ("error", str(error))


def main():
    comparisons = 0
    streams = 0
    errors = {"RunTooLong": 0, "BlockTooLong": 0}

    def check(symbols, alphabet, bound, sizes):
        nonlocal comparisons, streams
        expected = result(lambda: scalar(symbols, alphabet, bound))
        streams += 1
        if expected[0] == "error":
            errors[expected[1]] += 1
        for size in sizes:
            for representation in ("dense", "spans"):
                actual = result(lambda: chunked(symbols, alphabet, bound, size, representation))
                assert actual == expected, (symbols, alphabet, bound, size, representation)
                comparisons += 1

    # All short legal symbol prefixes, several output bounds and every chunk
    # width up to the input length. Non-identity alphabet tests label equivariance.
    for alphabet in ([203], [203, 17], [203, 17, 99]):
        eob = len(alphabet) + 1
        for length in range(6):
            for prefix in itertools.product(range(eob), repeat=length):
                for bound in (0, 3, 100):
                    check(list(prefix) + [eob], alphabet, bound, range(1, length + 2))

    # Run-too-long must win while the run is still unflushed, even at bound zero.
    for bit in (0, 1):
        for length in (20, 21, 22, 23):
            for bound in (0, 10, 900000):
                check([bit] * length + [3], [7, 11], bound, (1, 2, 7))
    # Earlier overflow wins over a later run-weight failure.
    check([2, 2] + [0] * 22 + [3], [7, 11], 1, (1, 7))

    rng = random.Random(20261202)
    algebra_checks = 0
    for size in (1, 2, 3, 16, 256):
        alphabet = rng.sample(range(256), size)
        for _ in range(40):
            values = bytes(rng.choices(alphabet, k=128))
            symbols = encode_runs(values, alphabet)
            assert scalar(symbols, alphabet, len(values))[0] == values
            check(symbols, alphabet, len(values), (1, 7, 31, 128))
            packets, _ = plan(symbols, size + 1, len(values))
            thirds = [packets[:13], packets[13:49], packets[49:]]
            a, b, c = [summarize(part, size, "dense").permutation for part in thirds]
            assert compose(compose(a, b), c) == compose(a, compose(b, c))
            whole = summarize(packets, size, "dense").permutation
            assert compose(compose(a, b), c) == whole
            algebra_checks += 2

    # Direct equivariance across every input alphabet permutation and every
    # 3-letter rank sequence of length <=4 (not merely final-state agreement).
    equivariance = 0
    for length in range(5):
        for ranks in itertools.product(range(3), repeat=length):
            packets = [(rank, 1) for rank in ranks]
            summary = summarize(packets, 3, "dense")
            for alphabet in itertools.permutations((17, 99, 203)):
                state = list(alphabet)
                out = []
                for rank in ranks:
                    out.append(state.pop(rank))
                    state.insert(0, out[-1])
                assert bytes(alphabet[token] for token in summary.output) == bytes(out)
                assert compose(alphabet, summary.permutation) == bytes(state)
                equivariance += 1

    invalid = [([], [0]), ([0], [0]), ([3, 2], [0]), ([2, 2], [0]), ([2], [0, 0])]
    invalid_checks = 0
    for symbols, alphabet in invalid:
        for implementation in (scalar, chunked):
            try:
                implementation(symbols, alphabet, 10)
            except ValueError:
                invalid_checks += 1
            else:
                raise AssertionError("invalid scanner contract accepted")

    print(json.dumps({
        "seed": 20261202,
        "streams": streams,
        "differential_comparisons": comparisons,
        "error_streams": errors,
        "associativity_and_concatenation_checks": algebra_checks,
        "equivariance_checks": equivariance,
        "invalid_contract_checks": invalid_checks,
        "failures": 0,
        "source_sha256": {name: hashlib.sha256(Path(name).read_bytes()).hexdigest()
                          for name in ("probe.py", "verify.py")},
    }, indent=2))


if __name__ == "__main__":
    main()
