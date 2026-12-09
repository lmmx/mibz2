#!/usr/bin/env python3
"""Executable witnesses for the summary lower bound and two boundary traps."""

import itertools
import json
import math

from probe import compose, plan, summarize


reachable = 0
for size in range(1, 7):
    for target in itertools.permutations(range(size)):
        state = list(range(size))
        packets = []
        # Move target's entries to front in reverse target order.
        for token in reversed(target):
            rank = state.index(token)
            packets.append((rank, 1))
            state.insert(0, state.pop(rank))
        assert tuple(state) == target
        assert summarize(packets, size, "dense").permutation == bytes(target)
        reachable += 1

a = summarize([(1, 1), (2, 1)], 3, "dense")
b = summarize([(2, 1), (1, 1)], 3, "dense")
assert a.permutation != b.permutation  # Same rank histogram, distinct state.
assert compose(a.permutation, b.permutation) != compose(b.permutation, a.permutation)

whole, length = plan([0, 0, 3], 3, 10)
_, first = plan([0, 3], 3, 10)
_, second = plan([0, 3], 3, 10)
assert length == 3 and first + second == 2

print(json.dumps({
    "reachable_permutation_witnesses": reachable,
    "rank_histogram_counterexample": {
        "ranks_a": [1, 2], "ranks_b": [2, 1],
        "permutation_a": list(a.permutation), "permutation_b": list(b.permutation),
    },
    "run_split_counterexample": {"whole_length": length, "split_length": first + second},
    "full_256_state_minimum_bits": math.ceil(math.log2(math.factorial(256))),
    "full_256_state_minimum_whole_bytes": math.ceil(math.log2(math.factorial(256)) / 8),
    "failures": 0,
}, indent=2))
