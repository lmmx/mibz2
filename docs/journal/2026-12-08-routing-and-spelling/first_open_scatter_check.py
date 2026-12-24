"""Build a binary grammar's first-open emission tape by three rule-order passes.

Roots form an ordered forest. Every terminal has positive decoded width.
All counts refer to physical tape events before coalescing adjacent writes.
"""

from itertools import accumulate
from random import Random


def widths(rules):
    result = []
    for children in rules:
        result.append(1 if children is None else sum(result[c] for c in children))
    return result


def slots(names, start, width):
    for a in names:
        yield a, start
        start += width[a]


def scatter(rules, roots):
    width = widths(rules)
    end = sum(width[a] for a in roots)
    first = [end] * len(rules)
    forest = list(slots(roots, 0, width))
    for a, p in forest:
        first[a] = min(first[a], p)
    # Earliest occurrence of each child is reached from an earliest parent.
    for a in reversed(range(len(rules))):
        if rules[a] is not None and first[a] < end:
            for c, p in slots(rules[a], first[a], width):
                first[c] = min(first[c], p)
    count = [1] * len(rules)
    for a, children in enumerate(rules):
        if children is not None and first[a] < end:
            count[a] = sum(
                count[c] if p == first[c] else 1 for c, p in slots(children, first[a], width)
            )
    tape = [None] * sum(count[a] if p == first[a] else 1 for a, p in forest)
    base = [None] * len(rules)

    def distribute(occurrences, offset):
        for a, p in occurrences:
            if p == first[a]:
                assert base[a] is None
                base[a] = offset
                offset += count[a]
            else:
                assert first[a] + width[a] <= p and tape[offset] is None
                tape[offset] = (p, width[a], "copy", first[a])
                offset += 1

    distribute(forest, 0)
    for a in reversed(range(len(rules))):
        if base[a] is None:
            assert first[a] == end
        elif rules[a] is None:
            assert tape[base[a]] is None
            tape[base[a]] = (first[a], 1, "spell", a)
        else:
            distribute(slots(rules[a], first[a], width), base[a])
    return tape


def stack_oracle(rules, roots):
    width = widths(rules)
    first, tape = {}, []
    todo = list(reversed(list(slots(roots, 0, width))))
    while todo:
        a, p = todo.pop()
        if a in first:
            tape.append((p, width[a], "copy", first[a]))
        else:
            first[a] = p
            if rules[a] is None:
                tape.append((p, 1, "spell", a))
            else:
                todo.extend(reversed(list(slots(rules[a], p, width))))
    return tape


def overlay_event_count(tape, overlays):
    i = j = p = pieces = 0
    n = tape[-1][0] + tape[-1][1]
    while p < n:
        while tape[i][0] + tape[i][1] <= p:
            i += 1
        if j < len(overlays) and overlays[j][0] == p:
            p = overlays[j][1]
            j += 1
        else:
            end = tape[i][0] + tape[i][1]
            p = min(end, overlays[j][0]) if j < len(overlays) else end
        pieces += 1
    return pieces


def main():
    rng = Random(20261210)
    events = seam_cases = 0
    for _ in range(3000):
        rules = [None] * rng.randint(1, 4)
        for i in range(rng.randint(1, 30)):
            rules.append((rng.randrange(len(rules)), rng.randrange(len(rules))))
        roots = [rng.randrange(len(rules)) for _ in range(rng.randint(1, 10))]
        tape = scatter(rules, roots)
        assert tape == stack_oracle(rules, roots)
        events += len(tape)
        old = set(accumulate((w for _, w, _, _ in tape), initial=0))
        n = max(old)
        for _ in range(8):
            overlays = []
            p = rng.randrange(min(3, n + 1))
            while p < n:
                end = min(n, p + rng.randint(1, 9))
                overlays.append((p, end))
                p = end + rng.randint(0, 5)
            new_ends = {p for interval in overlays for p in interval} - old
            deleted = sum(any(a < p < b for a, b in overlays) for p in old)
            assert overlay_event_count(tape, overlays) == len(tape) + len(new_ends) - deleted
            seam_cases += 1
    print(
        f"3,000 labelled binary DAG forests, {events:,} tape events, {seam_cases:,} overlay seam identities; all agree"
    )


if __name__ == "__main__":
    main()
