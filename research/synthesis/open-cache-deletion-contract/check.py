#!/usr/bin/env python3
"""Exact paired demand-LRU accounting; no timing or corpus extrapolation."""
import itertools
import json
from pathlib import Path


def lru(events, sets=1, ways=2):
    """Event = (physical core, line); independent MRU lists per core/set."""
    state = {}
    misses = []
    for core, line in events:
        cache = state.setdefault((core, line % sets), [])
        misses.append(line not in cache)
        if line in cache:
            cache.remove(line)
        cache.insert(0, line)
        del cache[ways:]
    return misses


def timestamp_lru(events, sets=1, ways=2):
    """Separate reference with tags and timestamps, not list recency."""
    state = {}
    misses = []
    for tick, (core, line) in enumerate(events):
        cache = state.setdefault((core, line % sets), {})
        misses.append(line not in cache)
        if line not in cache and len(cache) == ways:
            del cache[min(cache, key=cache.get)]
        cache[line] = tick
    return misses


def stack_misses(events, sets=1, ways=2):
    """Previous same-core touch and distinct same-set lines since it."""
    out = []
    for i, (core, line) in enumerate(events):
        j = i - 1
        distinct = set()
        while j >= 0 and events[j] != (core, line):
            c, other = events[j]
            if c == core and other % sets == line % sets:
                distinct.add(other)
            j -= 1
        out.append(j < 0 or len(distinct) >= ways)
    return out


def paired(base, retained, added=(), sets=1, ways=2):
    """Retained is the ordered baseline event IDs; added=(before_index,event)."""
    additions = {}
    for position, event in added:
        additions.setdefault(position, []).append(event)
    candidate = []
    ids = []
    for position in range(len(retained) + 1):
        for event in additions.get(position, []):
            candidate.append(event)
            ids.append(None)
        if position < len(retained):
            index = retained[position]
            candidate.append(base[index])
            ids.append(index)
    b = lru(base, sets, ways)
    c = lru(candidate, sets, ways)
    assert b == timestamp_lru(base, sets, ways) == stack_misses(base, sets, ways)
    assert c == timestamp_lru(candidate, sets, ways) == stack_misses(candidate, sets, ways)
    retained_set = set(retained)
    selected = sum(m for i, m in enumerate(b) if i not in retained_set)
    externality = sum(b[i] - m for i, m in zip(ids, c) if i is not None)
    inserted = sum(m for i, m in zip(ids, c) if i is None)
    delta = sum(b) - sum(c)
    assert delta == selected + externality - inserted
    return {
        "baseline_misses": sum(b), "candidate_misses": sum(c),
        "skipped_baseline_misses": selected,
        "retained_miss_change": externality, "added_access_misses": inserted,
        "net_misses_removed": delta,
        "baseline_pattern": [int(x) for x in b],
        "candidate_pattern": [int(x) for x in c],
    }


def main():
    checks = 0
    for n in range(7):
        for word in itertools.product(range(3), repeat=n):
            base = [(0, x) for x in word]
            for ways in (1, 2, 3):
                for mask in range(1 << n):
                    retained = [i for i in range(n) if mask & (1 << i)]
                    paired(base, retained, ways=ways)
                    checks += 1
    inserted_checks = 0
    for word in itertools.product(range(3), repeat=4):
        base = [(0, x) for x in word]
        for at in range(5):
            for line in range(3):
                paired(base, list(range(4)), [(at, (0, line))])
                inserted_checks += 1

    # All entries are distinct packed u32 ranks; repeated lines are not repeated rows.
    ranks = [0, 16384, 32768, 49152, 1, 65536, 2]
    base = [(0, (4 * rank) // 64) for rank in ranks]
    deletion = paired(base, [0, 1, 2, 3, 5, 6], sets=1024, ways=4)
    assert deletion["skipped_baseline_misses"] == 0
    assert deletion["net_misses_removed"] == -1

    moved = paired([(0, 0), (0, 0)], [1])
    assert moved["skipped_baseline_misses"] == 1
    assert moved["net_misses_removed"] == 0

    # Four competing lines in the same set evict, despite only four intervening visits.
    eviction = [(0, x) for x in (0, 1024, 2048, 3072, 4096, 0)]
    assert lru(eviction, 1024, 4)[-1]
    # Many visits are harmless when the distinct-line working set fits.
    repeated = [(0, 0)] + [(0, 1)] * 4097 + [(0, 0)]
    assert not lru(repeated, 1024, 4)[-1]
    private = [(0, 0), (1, 0)]
    assert lru(private, 1024, 4) == [True, True]
    assert lru([(0, 0), (0, 0)], 1024, 4) == [True, False]

    # Base alignment varies, but every group of sixteen adjacent pairs has one split.
    splits = {}
    for offset in range(0, 64, 4):
        split = [rank for rank in range(16)
                 if (offset + 4 * rank) // 64 != (offset + 4 * (rank + 1)) // 64]
        assert len(split) == 1
        splits[str(offset)] = split[0]
    overhead = paired([(0, 0), (0, 0)], [0, 1], [(1, (0, 1))], ways=1)
    assert overhead["added_access_misses"] == 1
    assert overhead["retained_miss_change"] == -1

    # A legal labelled-permutation copy certificate, with distinct rows and a
    # fully walked donor, still need not skip hits. No claim of LF realizability.
    prefix = [0, 16384, 32768, 49152, 65536, 81920, 1, 16385, 32769]
    used = set(prefix)
    order = prefix + [rank for rank in range(81922) if rank not in used]
    succ = dict(zip(order, order[1:] + order[:1]))
    assert len(succ) == len(set(succ.values())) == 81922
    source, destination = (0, 16384), (1, 16385)
    assert all(d == s + 1 and succ[d] == succ[s] + 1
               for s, d in zip(source, destination))
    assert succ[source[-1]] == 32768 and succ[destination[-1]] == 32769
    # All source words are b"x": two walked bytes copy exactly to two holes.
    original = b"x" * len(prefix)
    repaired = bytearray(original)
    repaired[6:8] = b"??"
    repaired[6:8] = repaired[0:2]
    assert repaired == original
    copy_prefix = paired([(0, rank // 16) for rank in prefix],
                         [0, 1, 2, 3, 4, 5, 8], sets=1024, ways=4)
    assert copy_prefix["skipped_baseline_misses"] == 2

    report = {
        "certified_copy_prefix": {"ranks": prefix, **copy_prefix},
        "verdict": "EXACT-ACCOUNTING; ADJACENCY-AND-SELECTION-INSUFFICIENT",
        "exhaustive_deletion_cases": checks,
        "inserted_access_cases": inserted_checks,
        "skipped_hit_causes_miss": {"ranks": ranks, **deletion},
        "first_touch_moves": moved,
        "probe_interference": overhead,
        "alignment_offset_to_split_pair_first_rank": splits,
        "private_core_touch_misses": [1, 1],
        "same_core_touch_misses": [1, 0],
        "four_same_set_intervening_visits_evict": True,
        "4097_repeated_other_line_visits_evict": False,
    }
    path = Path(__file__).with_name("results.json")
    path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
