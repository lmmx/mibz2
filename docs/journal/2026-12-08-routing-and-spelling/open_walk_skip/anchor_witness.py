#!/usr/bin/env python3
"""Identical anchor and segment sets, opposite optimal four-lane schedules.

Python 3, standard library. Pass an existing directory to also export .bz2
fixtures and the corresponding last columns for an independent parser.
"""

import bz2
import hashlib
import itertools
import json
import sys
from pathlib import Path

if not __debug__:
    raise SystemExit("Assertions required")

SETS, WAYS, WIDTH = 1024, 4, 16
BAND = SETS * WIDTH
M, MARK, SEG = 67136, 2048, 4196
ANCHORS = tuple(MARK + a * SEG for a in range(16))
PREFIX = bytes(range(11))
N = M * (len(PREFIX) + 1)
CASES = {
    "together": ("01234" * 8, "01234" * 8),
    "apart": ("012" * 8 + "34" * 8, "34" * 8 + "012" * 8),
}


def cycles(n, f):
    seen = set()
    for start in range(n):
        if start in seen:
            continue
        x, cycle = start, []
        while x not in seen:
            seen.add(x)
            cycle.append(x)
            x = f(x)
        assert x == start
        yield cycle


def conflict(a, pattern):
    # One digit contributes a sweep of sets 0..99. Sets are visited in
    # doubling order so the incoming labels alternate in the last column.
    (sweep,) = cycles(100, lambda x: (2 * (x + 1)) % 101 - 1)
    assert sweep[0] == 0 and sweep[-1] == 50
    count = [0] * 5
    for h in map(int, pattern):
        for s in sweep:
            yield h * BAND + WIDTH * s + 8 * a + count[h]
        count[h] += 1
    assert count == [8] * 5


def build(patterns):
    # In each half of the filler, successors increase. Collect the 12 cycles
    # into one tape and isolate the few changed links when labelling F.
    spare = [x for x in range(M) if x % BAND >= 1600 and x not in ANCHORS]
    assert len(spare) == 59120
    size = 59112

    def dest(i):
        return 4 * ((2 * (i // 4 + 1)) % 14779 - 1) + i % 4

    runs = list(cycles(size, dest))
    assert len(runs) == 12
    tape = [spare[i] for run in runs for i in run] + spare[size:]
    paths, p = [], 0
    for a, anchor in enumerate(ANCHORS):
        mid = list(conflict(a, patterns[a])) if a < 2 else []
        q = p + SEG - 1 - len(mid)
        paths.append([anchor, tape[p], *mid, *tape[p + 1 : q]])
        p = q
    tour = list(itertools.chain.from_iterable(paths))
    assert p == len(tape) and sorted(tour) == list(range(M))
    f = [0] * M
    for x, y in zip(tour, tour[1:] + tour[:1]):
        f[x] = y

    # Assign one byte per contiguous F interval. Singleton source ranks can
    # point anywhere. Other intervals must have strictly increasing images.
    idx = {x: i for i, x in enumerate(spare)}

    def label(x):
        h, s = divmod(x, BAND)
        if s < 1600:
            if s // 16 != 50:
                return ("band", h, s // 16 < 50)
        elif x in idx:
            i = idx[x]
            if i < size and f[x] == spare[dest(i)]:
                return ("filler", i < size // 2)
        return ("one", x)

    first, last = bytearray(M), bytearray(M)
    symbol, prev = len(PREFIX) - 1, None
    for x, y in enumerate(f):
        key = label(x)
        if key != prev:
            symbol += 1
            prev = key
        else:
            assert f[x - 1] < y
        first[x] = last[y] = symbol
    assert sorted(range(M), key=last.__getitem__) == f
    assert max(len(list(g)) for _, g in itertools.groupby(last)) <= 16
    return paths, first, last, f


def verify(name, paths, first, last, f):
    # Lift every edge word to 0,1,...,10,F_core[x]. The extra column runs
    # are thick, and the first returns on the original ranks are unchanged.
    col = bytes(last) + b"".join(bytes([c]) * M for c in PREFIX)
    raw = b"".join(PREFIX + bytes([first[x]]) for path in paths for x in path)
    assert len(col) == len(raw) == N
    psi = sorted(range(N), key=col.__getitem__)
    x = MARK
    for i, byte in enumerate(raw):
        if i % 12 == 0:
            assert x == paths[i // (12 * SEG)][i // 12 % SEG]
            start = x
        else:
            assert x >= M
        x = psi[x]
        assert byte == col[x] and (x == MARK) == (i + 1 == N)
        if i % 12 == 11:
            assert x == f[start]

    # MTF front starts at 0, different from col[0]. Every maximal run of
    # width w contributes a literal followed by floor(log2 w) RUNA/B symbols.
    flags, records = [], 0
    for _, group in itertools.groupby(col):
        w = len(list(group))
        records += (w + 126) // 127
        flags.append(0)
        flags.extend([1] * (w.bit_length() - 1))
    step = len(flags) // 64
    sampled = sum(sum(flags[i * step : i * step + 64]) for i in range(64))
    assert 4096 < len(flags) <= 450000 and sampled >= 128
    assert records * 64 >= N and records * 10 < N
    packed = bz2.compress(raw, compresslevel=9)
    assert packed[:10] == b"BZh9" + bytes.fromhex("314159265359")
    assert int.from_bytes(packed[14:18], "big") >> 7 == MARK
    assert bz2.decompress(packed) == raw
    if len(sys.argv) == 2:
        out = Path(sys.argv[1])
        (out / (name + ".bz2")).write_bytes(packed)
        (out / (name + ".L")).write_bytes(col)
    return dict(
        column_sha256=hashlib.sha256(col).hexdigest(),
        records=records,
        symbols=len(flags),
        sample=sampled,
        alphabet=max(first) + 1,
    )


def misses(trace):
    sets = [[] for _ in range(SETS)]
    total = 0
    for line in trace:
        q = sets[line % SETS]
        if line in q:
            q.remove(line)
        else:
            total += 1
        q.insert(0, line)
        del q[WAYS:]
    return total


def edges(paths, order):
    # Immediate anchor consumption and hit, K-wide issue including the
    # failed batch, refill checks, then tag clearing. All waves tie.
    assert sorted(order) == list(range(16))
    yield from ANCHORS
    for k in range(0, 16, 4):
        wave = order[k : k + 4]
        if k == 0:
            for a in wave:
                yield from paths[a][:2]
        for i in range(1, SEG):
            for a in wave:
                yield paths[a][i]
        end = [ANCHORS[(a + 1) % 16] for a in wave]
        if k < 12:
            yield from end
            for x, a in zip(end, order[k + 4 : k + 8]):
                yield x
                yield from paths[a][:2]
        else:
            yield end[0]  # zero remaining, short-circuit any()
            yield from (end[0], end[3], end[2], end[1])
    yield from ANCHORS


def evaluate(paths, patterns):
    for a, path in enumerate(paths):
        assert len(path) == SEG and path[0] == ANCHORS[a]
        assert all(x // WIDTH % SETS >= 100 for x in path[:2])
        if a >= 2:
            assert all(x // WIDTH % SETS >= 100 for x in path)
    x, y = patterns
    traces = [
        x + y,
        y + x,
        "".join(i + j for i, j in zip(x, y)),
        "".join(j + i for i, j in zip(x, y)),
    ]
    cases = ["0_then_1", "1_then_0", "0_left", "1_left"]
    result = {}
    for key, word, prefix in zip(cases, traces, ([0, 2, 3, 4, 1], [1, 2, 3, 4, 0], [0, 1], [1, 0])):
        order = prefix + [i for i in range(16) if i not in prefix]
        per_set = misses(int(c) * SETS for c in word)
        total = misses(x // WIDTH for x in edges(paths, order))
        assert total == 4 * (SETS - 100) + 100 * per_set
        result[key] = total
    return result


def main():
    report = dict(n=N, m=M, primary=MARK, cold=M // WIDTH, segment_rows=SEG)
    for name, patterns in CASES.items():
        paths, first, last, f = build(patterns)
        r = verify(name, paths, first, last, f)
        if name == "together":
            old, labels, links = paths, first, f
        else:
            assert labels == first
            for a, b in zip(old, paths):
                assert sorted(a) == sorted(b) and a[:2] == b[:2] and a[-1] == b[-1]
            report["changed_links"] = sum(x != y for x, y in zip(f, links))
        r["fills"] = evaluate(paths, patterns)
        report[name] = r
    a, b = (list(report[k]["fills"].values()) for k in CASES)
    assert min(a[:2]) > max(a[2:]) and max(b[:2]) < min(b[2:])
    report["minimax_regret"] = min(max(i - min(a), j - min(b)) for i, j in zip(a, b))
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
