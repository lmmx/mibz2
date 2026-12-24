"""Check decoded-byte tape splicing and affine-price overlay selection.

The base tape and candidate overlays are given. Costs belong to concrete
operations. The oracle tests every overlay subset on each small instance.
"""

from dataclasses import dataclass
from math import inf
from random import Random
from heapq import merge


@dataclass(frozen=True)
class Event:
    start: int
    end: int
    kind: str
    arg: object
    setup: int
    rate: int

    def cost(self, width):
        return self.setup + width * self.rate


def emit(out, event, start, end):
    assert len(out) == start and event.start <= start < end <= event.end
    offset = start - event.start
    width = end - start
    if event.kind == "spell":
        out.extend(event.arg[offset : offset + width])
    elif event.kind == "copy":
        src = event.arg + offset
        assert src + width <= start
        out.extend(out[src : src + width])
    else:
        motif = event.arg
        out.extend(motif[(offset + i) % len(motif)] for i in range(width))


def splice(base, chosen):
    out = bytearray()
    amount = pieces = i = j = 0
    while len(out) < base[-1].end:
        p = len(out)
        while base[i].end <= p:
            i += 1
        if j < len(chosen) and chosen[j].start == p:
            event, end = chosen[j], chosen[j].end
            j += 1
        else:
            event, end = base[i], base[i].end
            if j < len(chosen):
                end = min(end, chosen[j].start)
        emit(out, event, p, end)
        amount += event.cost(end - p)
        pieces += 1
    return out, amount, pieces


def best_cost(base, overlays):
    ends = merge(
        (0,), (b.end for b in base), (o.start for o in overlays), (o.end for o in overlays)
    )
    points = []
    for p in ends:
        if not points or points[-1] != p:
            points.append(p)
    index = {p: j for j, p in enumerate(points)}
    # closed: next baseline operation owes setup. opened: same operation continues.
    closed, opened = [inf] * len(points), [inf] * len(points)
    closed[0] = 0
    b = o = 0
    for j, (p, q) in enumerate(zip(points, points[1:])):
        while base[b].end <= p:
            b += 1
        if o < len(overlays) and overlays[o].start == p:
            event = overlays[o]
            k = index[event.end]
            closed[k] = min(closed[k], min(closed[j], opened[j]) + event.cost(event.end - p))
            o += 1
        event = base[b]
        charge = min(closed[j] + event.setup, opened[j]) + (q - p) * event.rate
        dest = closed if q == event.end else opened
        dest[j + 1] = min(dest[j + 1], charge)
    return min(closed[-1], opened[-1])


def make_instance(rng):
    base = []
    text = bytearray()
    for _ in range(rng.randint(2, 12)):
        start = len(text)
        width = rng.randint(1, 12)
        kind = rng.choice(["spell", "fill"] + (["copy"] if start else []))
        if kind == "spell":
            arg = bytes(rng.randrange(3) for _ in range(width))
        elif kind == "fill":
            arg = bytes(rng.randrange(3) for _ in range(rng.randint(1, 4)))
        else:
            arg = rng.randrange(start)
            width = min(width, start - arg)
        event = Event(start, start + width, kind, arg, rng.randrange(7), rng.randrange(5))
        base.append(event)
        emit(text, event, start, start + width)
    overlays = []
    p = rng.randint(1, 3)
    while p < len(text) and len(overlays) < 7:
        previous = [s for s in range(p) if text[s] == text[p]]
        if not previous or rng.randrange(3) == 0:
            p += 1
            continue
        source = rng.choice(previous)
        width = 1
        cap = min(p - source, len(text) - p)
        while width < cap and text[source + width] == text[p + width]:
            width += 1
        width = rng.randint(1, width)
        overlays.append(Event(p, p + width, "copy", source, rng.randrange(7), rng.randrange(5)))
        p += width
    return text, base, overlays


def main():
    rng = Random(20261209)
    configurations = 0
    for _ in range(1000):
        text, base, overlays = make_instance(rng)
        optimum = inf
        for mask in range(1 << len(overlays)):
            chosen = [event for j, event in enumerate(overlays) if mask & (1 << j)]
            out, cost, n_events = splice(base, chosen)
            assert out == text
            assert n_events <= len(base) + 2 * len(chosen)
            optimum = min(optimum, cost)
            configurations += 1
        assert optimum == best_cost(base, overlays)
    print(f"1,000 tapes, {configurations:,} overlay subsets, all outputs and optima agree")


if __name__ == "__main__":
    main()
