"""Enumerate trace partitions and unit-trace subsets on the five head-relative cases.
State compression is symbolic, so the closure is exact for every alphabet
with byte 1 and two or more further bytes. No finite word-length cap is used.
"""

from collections import deque


def canonical(trace):
    classes = {}
    return tuple(classes.setdefault(t, len(classes)) for t in trace)


def step(last_one, exits, classes, unit, *, repeat, new_one):
    # A count on a non-one byte is the only step observable against literal one.
    nonunit = tuple(x == 4 and not new_one for x in exits)
    out = tuple(0 if x == 4 else (x + 1 if repeat else 1) for x in exits)
    return (
        new_one,
        out,
        canonical(zip(classes, nonunit)),
        tuple(b and not v for b, v in zip(unit, nonunit)),
    )


def closure():
    # Encode the five admissible cases relative to the first word byte:
    # ordinary, matching literal streak 1/2/3, and pending count.
    queue = deque(
        step(b, range(5), (0,) * 5, (True,) * 5, repeat=True, new_one=b) for b in (False, True)
    )
    seen = set(queue)
    while queue:
        s = queue.popleft()
        choices = [(True, s[0]), (False, False)] + ([] if s[0] else [(False, True)])
        for repeat, b in choices:
            t = step(*s, repeat=repeat, new_one=b)
            if t not in seen:
                seen.add(t)
                queue.append(t)
    return seen


if __name__ == "__main__":
    seen = closure()
    partitions = {x[2] for x in seen}
    subsets = {x[3] for x in seen}
    print(
        len(seen),
        "reachable symbolic states;",
        len(partitions),
        "trace partitions;",
        len(subsets),
        "unit-trace subsets",
    )
    print(*sorted("".join(map(str, t)) for t in partitions))
    print(*sorted("".join("1" if b else "0" for b in m) for m in subsets))
    assert len(partitions) == 9
