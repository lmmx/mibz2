#!/usr/bin/env python3
"""Exact two-input query certificate, not a learned Wikidata policy."""
import importlib.util
import json
import itertools
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / 'docs/journal/2026-12-08-routing-and-spelling/open_walk_skip/anchor_witness.py'
spec = importlib.util.spec_from_file_location('witness', SOURCE)
w = importlib.util.module_from_spec(spec)
spec.loader.exec_module(w)
ORDERS = {
    '0_then_1': [0, 2, 3, 4, 1],
    '1_then_0': [1, 2, 3, 4, 0],
    '0_left': [0, 1],
    '1_left': [1, 0],
}
ORDERS = {k: v + [a for a in range(16) if a not in v] for k, v in ORDERS.items()}


def events(paths, labels, order, shift):
    def edge(x, kind):
        return (x // 16, 'edge', kind)

    def word(x):
        code = labels[x]
        yield (65536 + (code // 64 + shift) % 65536, 'length', 'dictionary')
        yield (131072 + (code // 4 + shift) % 65536, 'inline', 'dictionary')

    def start(a):
        yield edge(paths[a][0], 'startup')
        yield from word(paths[a][0])
        yield edge(paths[a][1], 'lookahead')

    for x in w.ANCHORS:
        yield edge(x, 'tag_set')
    for k in range(0, 16, 4):
        wave = order[k:k + 4]
        if k == 0:
            for a in wave:
                yield from start(a)
        for i in range(1, w.SEG):
            for a in wave:
                yield edge(paths[a][i], 'dispatch')
            for a in wave:
                yield from word(paths[a][i])
        end = [w.ANCHORS[(a + 1) % 16] for a in wave]
        if k < 12:
            for x in end:
                yield edge(x, 'failed_issue')
            for x, a in zip(end, order[k + 4:k + 8]):
                yield edge(x, 'refill_control')
                yield from start(a)
        else:
            yield edge(end[0], 'failed_issue')
            for x in (end[0], end[3], end[2], end[1]):
                yield edge(x, 'refill_control')
    for x in w.ANCHORS:
        yield edge(x, 'tag_restore')


def replay(tape):
    cache = [[] for _ in range(1024)]
    seen = set()
    demand, cold, refill, kind = Counter(), Counter(), Counter(), Counter()
    for line, region, event in tape:
        demand[region] += 1
        kind[event] += 1
        q = cache[line % 1024]
        if line in q:
            q.remove(line)
        else:
            if line in seen:
                refill[region] += 1
            else:
                cold[region] += 1
        seen.add(line)
        q.insert(0, line)
        del q[4:]
    return dict(demands=dict(demand), compulsory=dict(cold), refills=dict(refill),
                events=dict(kind), fills=sum(cold.values()) + sum(refill.values()))


def main():
    inputs = {name: w.build(patterns) for name, patterns in w.CASES.items()}
    a, b = inputs.values()
    diffs = [i for i, (x, y) in enumerate(zip(a[3], b[3])) if x != y]
    assert len(diffs) == 32
    query = diffs[0]
    assert query not in w.ANCHORS
    assert a[1] == b[1]
    for pa, pb in zip(a[0], b[0]):
        assert sorted(pa) == sorted(pb) and pa[:2] == pb[:2] and pa[-1] == pb[-1]
    # The online routine uses only these constants and one edge read. The
    # caller, not this routine, supplies the two-input membership promise.
    replies = {a[3][query]: 'together', b[3][query]: 'apart'}
    assert len(replies) == 2
    chosen = {'together': '0_left', 'apart': '1_then_0'}
    output = dict(query_row=query, query_line=query // 16,
                  expected_successors=replies, changed_successors=len(diffs),
                  offline_table_comparisons=w.M, layouts={})
    for shift in (0, 341, 683):
        layout = {}
        for name, (paths, labels, last, f) in inputs.items():
            assert replies.get(f[query]) == name
            assert replies.get(-1) is None
            arms = {}
            for key, order in ORDERS.items():
                tape = list(events(paths, labels, order, shift))
                edge_tape = [x for x in tape if x[1] == 'edge']
                assert [x[0] for x in edge_tape] == [x // 16 for x in w.edges(paths, order)]
                assert replay(edge_tape)['fills'] == w.evaluate(paths, w.CASES[name])[key]
                arms[key] = replay(tape)
                assert arms[key]['events']['startup'] == 16
                assert arms[key]['events']['dispatch'] == w.M - 16
                assert arms[key]['events']['dictionary'] == 2 * w.M
                if key == chosen[name]:
                    paid = replay([(query // 16, 'edge', 'selector_query'), *tape])
            best = min(v['fills'] for v in arms.values())
            layout[name] = dict(arms=arms, selected=chosen[name], paid=paid,
                                class_oracle=best, paid_excess_over_class_oracle=paid['fills'] - best)
        output['layouts'][shift] = layout
    # Zero-query edge-only deterministic minimax regret, exact finite family.
    costs = {name: w.evaluate(v[0], w.CASES[name]) for name, v in inputs.items()}
    output['zero_query_edge_minimax_regret'] = min(
        max(costs[n][key] - min(costs[n].values()) for n in inputs) for key in ORDERS)
    assert output['zero_query_edge_minimax_regret'] == 2800
    # A three-cut switch stays a single path, with the same start/end and
    # unordered row set, but changes only those three successor replies.
    switch_checks = 0
    for size in range(5, 13):
        path = list(range(size))
        for u, v, z in itertools.combinations(path[1:-1], 3):
            links = list(range(1, size)) + [0]
            links[u], links[v], links[z] = links[v], links[z], links[u]
            seen, x = [], 0
            while x not in seen:
                seen.append(x)
                x = links[x]
            assert x == 0 and len(seen) == size
            assert seen[:2] == path[:2] and seen[-1] == path[-1]
            switch_checks += 1
    # Concrete outsider indistinguishable to the one-query selector.
    paths, labels, last, f = inputs['together']
    cuts = [x for x in paths[0][1:-1] if x != query][:3]
    g = f.copy()
    u, v, z = cuts
    g[u], g[v], g[z] = f[v], f[z], f[u]
    assert g[query] == f[query] and g not in [a[3], b[3]]
    x, seen = w.MARK, set()
    for _ in range(w.M):
        assert x not in seen
        seen.add(x)
        x = g[x]
    assert x == w.MARK and len(seen) == w.M
    output['membership_certificate'] = dict(
        model='arbitrary retained single cycle, fixed segment row sets/start/first successor/end',
        required_edge_queries_at_least=w.M - 4 * len(w.ANCHORS),
        compulsory_edge_lines_at_least=(w.M - 4 * len(w.ANCHORS) + 15) // 16,
        three_cut_checks=switch_checks, outsider_cuts=cuts,
        bwt_realizability_of_outsider='not asserted')
    output['online_contract'] = 'one edge query under externally supplied two-input promise'
    output['general_policy_verdict'] = 'UNSEPARATED'
    print(json.dumps(output, indent=2, sort_keys=True))


if __name__ == '__main__':
    main()
