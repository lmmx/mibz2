"""Dense finite oracle/fixtures, deliberately outside the local operation."""
import itertools
import json
from pathlib import Path
import random
import resource
import signal
from repair import EMPTY, Location, Record, cat, repair, run, split

ROOT = Path(__file__).resolve().parent


def expand(word):
    stack, out = [word], []
    while stack:
        w = stack.pop()
        if w.atom is None:
            stack.extend((w.right, w.left))
        else:
            out.append(w.atom * w.steps)
    return b''.join(out)


def tree(words):
    if not words:
        return EMPTY
    if len(words) == 1:
        return run(words[0], 1)
    mid = len(words) // 2
    return cat(tree(words[:mid]), tree(words[mid:]))


def paths(p, anchors):
    result = {}
    for a in anchors:
        seq, at = [a], p[a]
        while at not in anchors:
            assert at not in seq
            seq.append(at)
            at = p[at]
        result[a] = (at, seq)
    return result


def setup(p, anchors, labels):
    pp = paths(p, anchors)
    recs, locs = {}, {}
    for a, (b, seq) in pp.items():
        recs[a] = Record(a, b, tree([labels[z] for z in seq]))
        for i, z in enumerate(seq):
            locs[z] = Location(a, i, z, p[z])
    return recs, locs


def check_case(p, anchors, labels, pairs, counts):
    recs, locs = setup(p, anchors, labels)
    assert len(locs) == len(p)
    for x, y in pairs:
        updates, detached = repair(recs, locs[x], locs[y])
        pp = list(p)
        pp[x], pp[y] = pp[y], pp[x]
        actual = paths(pp, anchors)
        counts['swaps'] += 1
        counts['same_segment' if locs[x].anchor == locs[y].anchor else 'different_segment'] += 1
        assert len(updates) <= 2
        for a, (target, seq) in actual.items():
            got = updates.get(a, recs[a])
            assert got.target == target
            assert got.word.steps == len(seq)
            assert expand(got.word) == b''.join(labels[z] for z in seq)
            counts['anchor_records'] += 1
        covered = {z for _, seq in actual.values() for z in seq}
        if detached is None:
            assert covered == set(range(len(p)))
        else:
            cycle, at = [detached.source], pp[detached.source]
            while at != detached.source:
                assert at not in cycle
                cycle.append(at)
                at = pp[at]
            assert set(cycle) == set(range(len(p))) - covered
            assert detached.word.steps == len(cycle)
            assert expand(detached.word) == b''.join(labels[z] for z in cycle)
            promoted = paths(pp, anchors | {detached.source})
            assert {z for _, seq in promoted.values() for z in seq} == set(range(len(p)))
            assert promoted[detached.source] == (detached.source, cycle)
            counts['promotions'] += 1


def all_cycles(p):
    left, out = set(range(len(p))), []
    while left:
        at, cycle = min(left), set()
        while at not in cycle:
            cycle.add(at)
            at = p[at]
        left -= cycle
        out.append(cycle)
    return out


def main():
    counts = dict(swaps=0, same_segment=0, different_segment=0, anchor_records=0,
                  promotions=0, covering_inputs=0, random_inputs=0, malformed=0)
    for n in range(1, 7):
        pairs = list(itertools.combinations(range(n), 2))
        for p in itertools.permutations(range(n)):
            cycles = all_cycles(p)
            for mask in range(1, 1 << n):
                anchors = {i for i in range(n) if mask >> i & 1}
                if not all(c & anchors for c in cycles):
                    continue
                for labels in ([bytes([i]) for i in range(n)],
                               [b'' if i % 3 == 0 else b'aa' if i % 3 == 1 else b'b' for i in range(n)]):
                    check_case(p, anchors, labels, pairs, counts)
                    counts['covering_inputs'] += 1
    rng = random.Random(20261202)
    for _ in range(500):
        n = rng.randrange(7, 65)
        p = list(range(n))
        rng.shuffle(p)
        anchors = {rng.choice(sorted(c)) for c in all_cycles(p)}
        anchors.update(i for i in range(n) if rng.random() < 0.15)
        labels = [rng.choice([b'', b'a', b'bc', b'ddd']) for _ in range(n)]
        pairs = [tuple(rng.sample(range(n), 2)) for _ in range(12)]
        check_case(p, anchors, labels, pairs, counts)
        counts['random_inputs'] += 1

    # Non-covering old maps agree, but swaps involving an omitted cycle differ.
    p, q, anchors, labels = [1, 0, 3, 2], [1, 0, 2, 3], {0}, [b'a', b'b', b'c', b'd']
    assert paths(p, anchors) == paths(q, anchors)
    repaired = []
    for perm in (p, q):
        perm[1], perm[2] = perm[2], perm[1]
        repaired.append(b''.join(labels[z] for z in paths(perm, anchors)[0][1]))
    assert repaired == [b'abdc', b'abc']

    # Even full coverage plus endpoints/step lengths/words omits row locations.
    location_outputs = []
    for perm in ([1, 2, 0], [2, 0, 1]):
        assert len(paths(perm, {0})[0][1]) == 3
        perm[0], perm[1] = perm[1], perm[0]
        location_outputs.append(len(paths(perm, {0})[0][1]))
    assert location_outputs == [2, 1]

    recs, locs = setup([1, 2, 0], {0}, [b'a', b'', b'cc'])
    bad = [
        lambda: repair(recs, locs[0], locs[0]),
        lambda: repair(recs, Location(9, 0, 9, 0), locs[1]),
        lambda: repair(recs, Location(0, -1, 1, 2), locs[2]),
        lambda: repair(recs, Location(0, 3, 1, 2), locs[2]),
        lambda: repair(recs, Location(0, 0, 1, 2), locs[2]),
        lambda: repair(recs, Location(0, 1, 0, 2), locs[2]),
        lambda: repair(recs, Location(0, 2, 2, 1), locs[1]),
        lambda: repair(recs, Location(0, 1, 1, 2), Location(0, 1, 2, 2)),
        lambda: repair(recs, Location(0, 0, 0, 0), locs[2]),
        lambda: repair({0: Record(1, 0, run(b'a', 3))}, locs[0], locs[2]),
        lambda: repair({0: Record(0, 0, EMPTY)}, locs[0], locs[2]),
        lambda: split(run(b'a', 3), 4),
        lambda: split(run(b'a', 3), True),
        lambda: run('a', 1),
        lambda: run(b'a', -1),
    ]
    for f in bad:
        try:
            f()
        except ValueError:
            counts['malformed'] += 1
        else:
            raise AssertionError('malformed local fixture accepted')

    n = 1 << 60
    huge = {0: Record(0, 0, run(b'ab', n))}
    updates, detached = repair(huge, Location(0, 7, 7, 8), Location(0, n - 2, n - 2, n - 1))
    assert updates[0].word.steps == 9
    assert detached.word.steps == n - 9
    assert detached.source == 8
    assert expand(updates[0].word) == b'ab' * 9
    counts['huge_steps'] = n

    # Iterative cut handles a skew input too; no logarithmic-height promise.
    skew = EMPTY
    for _ in range(1500):
        skew = cat(skew, run(b'', 1))
    left, right = split(skew, 1)
    assert (left.steps, right.steps) == (1, 1499)
    counts['skew_steps'] = 1500
    result = {'checks': counts, 'missing_coverage_counterexample': [x.decode() for x in repaired], 'missing_location_counterexample_steps': location_outputs, 'failures': 0}
    rendered = json.dumps(result, indent=2, sort_keys=True) + '\n'
    if '--check' in __import__('sys').argv:
        assert (ROOT / 'data/finite.json').read_text() == rendered
    else:
        (ROOT / 'data/finite.json').write_text(rendered)
    print(rendered, end='')


if __name__ == '__main__':
    resource.setrlimit(resource.RLIMIT_AS, (512 * 1024 * 1024,) * 2)
    resource.setrlimit(resource.RLIMIT_CPU, (300, 300))
    signal.alarm(300)
    main()
