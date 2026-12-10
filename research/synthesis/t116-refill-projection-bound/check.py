#!/usr/bin/env python3
"""Exact joint paging relaxation; standard library only, no measured timing."""
import argparse
import itertools
import json
from collections import Counter, defaultdict
from functools import lru_cache


def optimum(a, b, ways, costs=None):
    """Minimise fills over every merge and replacement, preserving both orders."""
    a, b = tuple(a), tuple(b)
    assert ways >= 1
    if costs is not None:
        assert all(costs[x] in (0, 1) for x in set(a) | set(b))

    @lru_cache(None)
    def solve(i, j, cache):
        if i == len(a) and j == len(b):
            return 0
        best = len(a) + len(b) + 1
        for which, seq, pos in ((0, a, i), (1, b, j)):
            if pos == len(seq):
                continue
            line = seq[pos]
            ni, nj = i + (which == 0), j + (which == 1)
            if line in cache:
                best = min(best, solve(ni, nj, cache))
            else:
                victims = cache if len(cache) == ways else (None,)
                for victim in victims:
                    after = tuple(sorted((set(cache) - {victim}) | {line}))
                    best = min(best, (1 if costs is None else costs[line]) + solve(ni, nj, after))
        return best

    answer = solve(0, 0, ())
    return answer, solve.cache_info().currsize


def belady(trace, ways):
    """Independent fixed-order optimum: evict furthest future use."""
    cache, misses = set(), 0
    for i, line in enumerate(trace):
        if line in cache:
            continue
        misses += 1
        if len(cache) == ways:
            def distance(x):
                return next((j for j in range(i + 1, len(trace)) if trace[j] == x), len(trace))
            cache.remove(max(cache, key=lambda x: (distance(x), x)))
        cache.add(line)
    return misses


def replacement_costs(trace, ways, costs):
    """Separate forward enumeration of every cache history for one fixed trace."""
    histories = {frozenset(): 0}
    for line in trace:
        after = {}
        for cache, cost in histories.items():
            if line in cache:
                after[cache] = min(after.get(cache, 10**9), cost)
            else:
                victims = cache if len(cache) == ways else (None,)
                for victim in victims:
                    nxt = (cache - {victim}) | {line}
                    after[nxt] = min(after.get(nxt, 10**9), cost + costs[line])
        histories = after
    return min(histories.values())


def merges(a, b):
    if not a:
        yield b
    elif not b:
        yield a
    else:
        for tail in merges(a[1:], b):
            yield (a[0],) + tail
        for tail in merges(a, b[1:]):
            yield (b[0],) + tail


def replay(events, ways, sets, line_bytes):
    cache = defaultdict(list)
    seen = set()
    ledger = defaultdict(Counter)
    for e in events:
        line = e['address'] // line_bytes
        slot = cache[line % sets]
        row = ledger[e['kind']]
        row['requests'] += 1
        if line not in slot:
            row['fills'] += 1
            row['compulsory' if line not in seen else 'refills'] += 1
            if len(slot) == ways:
                slot.pop(0)
        else:
            slot.remove(line)
        slot.append(line)
        seen.add(line)
    total = Counter()
    for row in ledger.values():
        total.update(row)
    assert total['fills'] == total['compulsory'] + total['refills']
    return dict(total), {k: dict(v) for k, v in sorted(ledger.items())}


def certificate(events, ways=4, sets=1024, line_bytes=64):
    """Exact per-set floor for complete input events and their owner projections.

    Owner None events are still paid by replay and global compulsory reads;
    only their repeat ordering is relaxed for the bound. Every owner stream
    includes all its event kinds, including dictionary and retries.
    """
    assert ways >= 1 and sets >= 1 and line_bytes >= 1
    projections = defaultdict(lambda: defaultdict(list))
    all_lines = set()
    for e in events:
        assert isinstance(e['address'], int) and e['address'] >= 0
        line = e['address'] // line_bytes
        all_lines.add(line)
        if e['owner'] is not None:
            projections[line % sets][e['owner']].append(line)
    singleton_refills = pair_refills = state_count = 0
    proof = []
    for slot, owners in sorted(projections.items()):
        streams = list(sorted(owners.items()))
        best_single, best_pair, winner = 0, 0, None
        for name, a in streams:
            value, states = optimum(a, (), ways)
            state_count += states
            best_single = max(best_single, value - len(set(a)))
        best_pair = best_single
        for (an, a), (bn, b) in itertools.combinations(streams, 2):
            value, states = optimum(a, b, ways)
            state_count += states
            extra = value - len(set(a) | set(b))
            if extra > best_pair:
                best_pair, winner = extra, [an, bn]
        singleton_refills += best_single
        pair_refills += best_pair
        proof.append({'set': slot, 'singleton_refills': best_single,
                      'pair_refills': best_pair, 'strict_pair': winner})
    total, ledger = replay(events, ways, sets, line_bytes)
    floor = len(all_lines) + pair_refills
    assert floor <= total['fills']
    return {'geometry': {'ways': ways, 'sets': sets, 'line_bytes': line_bytes},
            'observed': total, 'ledger': ledger,
            'global_compulsory': len(all_lines),
            'singleton_fill_floor': len(all_lines) + singleton_refills,
            'pair_fill_floor': floor,
            'maximum_refill_saving_vs_observed': total['fills'] - floor,
            'dp_states': state_count, 'per_set': proof}


def event(line, kind='edge', owner='a'):
    return {'address': 64 * line, 'kind': kind, 'owner': owner}


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--input', help='JSON containing events, ways, sets, line_bytes')
    args = p.parse_args()
    if args.input:
        with open(args.input) as f:
            data = json.load(f)
        print(json.dumps(certificate(**data), indent=2, sort_keys=True))
        return
    # Frozen exhaustive domain: every pair of ternary streams of lengths 0..3,
    # and capacities 1,2,3; compare against enumerate-all-merges + Belady.
    streams = [x for n in range(4) for x in itertools.product(range(3), repeat=n)]
    checked = 0
    for a, b in itertools.product(streams, repeat=2):
        for ways in (1, 2, 3):
            exact, _ = optimum(a, b, ways)
            brute = min(belady(t, ways) for t in merges(a, b))
            assert exact == brute, (a, b, ways, exact, brute)
            checked += 1
    # Shared-refill trap: summing single-stream refill minima double counts.
    a = tuple(range(5)) * 2
    single, _ = optimum(a, (), 4)
    joint, _ = optimum(a, a, 4)
    assert joint == single and single > 5
    # Mixed regions at one fixed set: disjoint streams each require a refill.
    # Dict is not put in a separate cache. Ownerless setup/retry/tag traffic is
    # charged in the observed ledger, even where its ordering is relaxed.
    events = [event(100, 'tag_write', None), event(101, 'startup', None)]
    for owner, offset in (('a', 0), ('b', 10)):
        for line in tuple(range(5)) * 2:
            kind = 'dictionary' if line == 4 else 'edge'
            events.append(event(offset + line, kind, owner))
    events += [event(0, 'retry', None), event(100, 'tag_restore', None)]
    witness = certificate(events, sets=1)
    assert witness['pair_fill_floor'] > witness['singleton_fill_floor']
    # Full event-stream projection floor must stay below every interleaving.
    finite_bounds = 0
    for a, b in itertools.product(streams, repeat=2):
        bound = optimum(a, b, 2)[0]
        for t in merges(a, b):
            observed = replay([event(x) for x in t], 2, 1, 64)[0]
            assert bound <= observed.get('fills', 0)
            finite_bounds += 1
    # Independently enumerate merge order and replacement histories with costs.
    binary = [x for n in range(4) for x in itertools.product(range(2), repeat=n)]
    weighted_cases = 0
    for a, b in itertools.product(binary, repeat=2):
        for weights in ((0, 1), (1, 0), (1, 1)):
            costs = dict(enumerate(weights))
            for ways in (1, 2):
                got = optimum(a, b, ways, costs)[0]
                want = min(replacement_costs(t, ways, costs) for t in merges(a, b))
                assert got == want, (a, b, ways, costs, got, want)
                weighted_cases += 1
    mixed = (0, 1, 2, 3, 4, 0, 1, 2, 3)
    edge_costs = {x: int(x < 4) for x in mixed}
    mixed_edge_floor = optimum(mixed, (), 4, edge_costs)[0]
    edge_only_floor = optimum(tuple(x for x in mixed if x < 4), (), 4)[0]
    assert mixed_edge_floor > edge_only_floor
    print(json.dumps({'verdict': 'BOUND_VERIFIED; physical crossover UNSEPARATED',
                      'exhaustive_optimum_cases': checked,
                      'exhaustive_weighted_cases': weighted_cases,
                      'dictionary_forced_edge_refill': {
                          'mixed_trace': mixed, 'dictionary_line': 4,
                          'compulsory_edge_lines': 4,
                          'edge_only_fill_floor': edge_only_floor,
                          'mixed_edge_fill_floor': mixed_edge_floor},
                      'exhaustive_LRU_bound_cases': finite_bounds,
                      'shared_refill_counterexample': {
                          'single_fills': single, 'joint_fills': joint,
                          'incorrect_sum_refill_floor': 5 + 2 * (single - 5)},
                      'mixed_fixed_layout_witness': witness}, indent=2, sort_keys=True))


if __name__ == '__main__':
    main()
