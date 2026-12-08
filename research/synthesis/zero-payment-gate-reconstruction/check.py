"""Compile and independently check the journal's S/T/J/K Boolean gate."""

from __future__ import annotations

import bisect
import collections
import itertools
import json
from pathlib import Path
import random
import sys

ROOT = Path(__file__).resolve().parents[3]
JOURNAL = ROOT / "docs/journal/2026-12-08-routing-and-spelling"
sys.path.insert(0, str(JOURNAL))
from exchange_strata import Band, perm_of, reduced, single_cycle, tau_classes
from horn_zero_payment_check import static_marks
from wake_rule_check import closure_global


def boolean_model(system):
    """Each gate is OR of two AND-terms; an empty term means true."""
    values = [False] * len(system)
    while True:
        nxt = [any(all(values[i] for i in term) for term in gate) for gate in system]
        if nxt == values:
            return values
        assert all(not old or new for old, new in zip(values, nxt))
        values = nxt


class Layout:
    def __init__(self):
        self.n = 0
        self.top = {}
        self.bottom = {}
        self.bands = {}
        self.used_bottom = set()

    def interval(self, name, top_widths, bottom_widths):
        assert sum(top_widths) == sum(bottom_widths)
        start = self.n
        for surface, widths in ((self.top, top_widths), (self.bottom, bottom_widths)):
            pos = start
            for i, width in enumerate(widths):
                surface[name, i] = (pos, width)
                pos += width
        self.n = pos
        return start

    def match(self, top, bottom):
        x, w = self.top[top]
        y, v = self.bottom[bottom]
        assert w == v and top not in self.bands and bottom not in self.used_bottom
        self.bands[top] = Band(x, y, w)
        self.used_bottom.add(bottom)

    def remote_start(self, name):
        self.interval(name, [2], [1, 1])
        return name, 0

    def remote_end(self, name):
        self.interval(name, [1, 1], [2])
        return name, 0

    def close_one_cycle(self):
        partial = {b.top + j: b.bottom + j for b in self.bands.values() for j in range(b.width)}
        starts = sorted(set(range(self.n)) - set(partial.values()))
        top_at = {
            pos: key
            for key, (pos, width) in self.top.items()
            if key not in self.bands and width == 1
        }
        bottom_at = {
            pos: key
            for key, (pos, width) in self.bottom.items()
            if key not in self.used_bottom and width == 1
        }
        assert set(starts) == set(bottom_at)
        visited = set()
        ends = []
        for start in starts:
            x = start
            while x in partial:
                assert x not in visited, "partial permutation already has a cycle"
                visited.add(x)
                x = partial[x]
            assert x in top_at and x not in visited
            visited.add(x)
            ends.append(x)
        assert visited == set(range(self.n))
        for end, start in zip(ends, starts[1:] + starts[:1]):
            self.match(top_at[end], bottom_at[start])
        assert len(self.bands) == len(self.top) == len(self.used_bottom)
        assert single_cycle(perm_of(self.bands))
        return len(starts)


def compile_system(system):
    uses = collections.Counter(i for gate in system for term in gate for i in term)
    assert all(0 <= i < len(system) and count <= 4 for i, count in uses.items())
    layout = Layout()
    gates = []
    outputs = []
    for i in range(len(system)):
        names = [f"{i}:{part}" for part in ("S", "T", "J", "K")]
        s, t, j, k = names
        sp = layout.interval(s, [9, 1], [8, 2])
        tp = layout.interval(t, [8, 2], [9, 1])
        layout.interval(j, [8], [2, 2, 2, 2])
        layout.interval(k, [2, 2, 2, 2], [8])
        layout.match((s, 0), (t, 0))
        layout.match((j, 0), (s, 0))
        layout.match((t, 0), (k, 0))
        gates.append(names)
        outputs.append((sp + 8, tp + 8))
    slots = collections.Counter()

    def wire(source, target, signals):
        for signal in signals:
            slot = slots[signal]
            slots[signal] += 1
            assert slot < 4
            _, _, j, k = gates[signal]
            layout.match(source, (j, slot))
            source = k, slot
        layout.match(source, target)

    for i, (left, right) in enumerate(system):
        s, t, _, _ = gates[i]
        wire(layout.remote_start(f"{i}:start"), (s, 1), left)
        wire((t, 1), layout.remote_end(f"{i}:end"), right)
    # Thread every unused channel once through the same private auxiliary wire.
    auxiliary = [i for i in range(len(system)) for _ in range(4 - slots[i])]
    wire(layout.remote_start("aux:start"), layout.remote_end("aux:end"), auxiliary)
    paths = layout.close_one_cycle()
    return layout.bands, outputs, paths


def horn_model(bands):
    """Row-gap implementation independent of the journal connection helper."""
    n = sum(b.width for b in bands.values())
    p = perm_of(bands)
    top_cuts = {b.top for b in bands.values()} | {n}
    bottom_cuts = {b.bottom for b in bands.values()} | {n}
    boundaries = sorted(top_cuts | bottom_cuts)
    marked = top_cuts & bottom_cuts
    clauses = []
    for start in sorted(bottom_cuts - {0, n}):
        gap = start
        blockers = set()
        seen = set()
        while gap not in top_cuts:
            assert gap not in seen and p[gap - 1] + 1 == p[gap]
            seen.add(gap)
            gap = p[gap]
            if gap not in top_cuts:
                at = bisect.bisect_left(boundaries, gap)
                assert boundaries[at] != gap
                blockers.update((boundaries[at - 1], boundaries[at]))
        if gap == start:
            continue  # common cuts are facts
        successors = [boundaries[bisect.bisect_right(boundaries, x)] for x in (start, gap)]
        clauses.append((start, gap, blockers, successors))
    rounds = 0
    while True:
        additions = set()
        for start, end, blockers, successors in clauses:
            if blockers <= marked and any(x in marked for x in successors):
                additions.update((start, end))
        additions -= marked
        if not additions:
            break
        marked |= additions
        rounds += 1
    return marked, marked == set(boundaries), rounds, len(clauses)


def three_arrow(bands):
    """Local implementation; importing the old checker runs its entire census."""
    n = sum(b.width for b in bands.values())
    result = {}
    for key in sorted(bands, key=lambda key: bands[key].top):
        b = bands[key]
        k, h = n, n + b.width
        n += 2 * b.width
        result["A", key] = Band(b.top, k, b.width)
        result["B", key] = Band(k, h, b.width)
        result["C", key] = Band(h, b.bottom, b.width)
    return result


def check_system(name, system):
    values = boolean_model(system)
    bands, outputs, paths = compile_system(system)
    row = {"name": name, "system": system, "values": values, "paths": paths, "variants": {}}
    for variant, current in (("marked", bands), ("three_arrow", three_arrow(bands))):
        assert single_cycle(perm_of(current)), (name, variant, "cycle")
        marked, complete, rounds, clauses = horn_model(current)
        actual = []
        for a, b in outputs:
            assert (a in marked) == (b in marked)
            actual.append(a in marked)
        assert actual == values, (name, variant, "gate values", actual, values)
        assert complete == all(values), (name, variant, "completion")
        assert static_marks(current, sum(b.width for b in current.values()))[0] == complete
        geometric = dict(current)
        steps = closure_global(geometric)
        assert (len(geometric) == 1) == complete, (name, variant, "geometric")
        _, orders = tau_classes(current)
        if variant == "three_arrow":
            assert reduced(current) and all(order > 0 for order in orders)
        row["variants"][variant] = {
            "rows": sum(b.width for b in current.values()),
            "bands": len(current),
            "horn_rounds": rounds,
            "clauses": clauses,
            "free_steps": steps,
            "residual_bands": len(geometric),
            "orders": orders,
        }
    return row


def cases():
    for size in (1, 2):
        terms = [()] + [(i,) for i in range(size)]
        if size == 2:
            terms.append((0, 1))
        for number, wires in enumerate(itertools.product(terms, repeat=2 * size)):
            uses = collections.Counter(itertools.chain.from_iterable(wires))
            if max(uses.values(), default=0) <= 4:
                yield f"exhaustive-{size}-{number}", list(zip(wires[::2], wires[1::2]))
    for op in ("and", "or"):
        for a, b in itertools.product((False, True), repeat=2):
            system = [((), ()) if a else ((2,), (2,)), ((), ()) if b else ((2,), (2,))]
            system.append(((0, 1), (0, 1)) if op == "and" else ((0,), (1,)))
            assert all(boolean_model(system)) == (a and b if op == "and" else a or b)
            yield f"truth-{op}-{int(a)}-{int(b)}", system
    rng = random.Random(182530)
    for number in range(100):
        size = 3 + number % 8
        available = list(range(size)) * 4
        rng.shuffle(available)
        wires = []
        for _ in range(2 * size):
            count = rng.choice((1, 1, 2) if number % 3 == 0 else (0, 1, 2))
            wires.append(tuple(available.pop() for _ in range(min(count, len(available)))))
        yield f"random-{number}", list(zip(wires[::2], wires[1::2]))


def circuit_cases():
    rng = random.Random(182531)
    for number in range(32):
        gate_count = 1 + number % 8
        uses = collections.Counter()
        circuit = []
        for gate in range(2, 2 + gate_count):
            op = rng.choice(("and", "or"))
            price = 2 if op == "and" else 1
            eligible = [i for i in range(gate) if uses[i] + price <= 4]
            assert len(eligible) >= 2
            operands = rng.sample(eligible, 2)
            uses.update({i: price for i in operands})
            circuit.append((op, operands))
        for a, b in itertools.product((False, True), repeat=2):
            ordinary = [a, b]
            for op, operands in circuit:
                bits = [ordinary[i] for i in operands]
                ordinary.append(all(bits) if op == "and" else any(bits))
            output = len(ordinary) - 1
            system = [((), ()) if bit else ((output,), (output,)) for bit in (a, b)]
            for op, operands in circuit:
                left, right = operands
                system.append(
                    ((left, right), (left, right)) if op == "and" else ((left,), (right,))
                )
            assert all(boolean_model(system)) == ordinary[-1]
            yield f"circuit-{number}-{int(a)}-{int(b)}", system


def main():
    extension = "--circuits" in sys.argv
    out = Path(__file__).with_name("circuits.jsonl" if extension else "results.jsonl")
    rows = []
    with out.open("w") as stream:
        for name, system in circuit_cases() if extension else cases():
            row = check_system(name, system)
            rows.append(row)
            stream.write(json.dumps(row, sort_keys=True) + "\n")
    summary = {
        "cases": len(rows),
        "complete": sum(all(row["values"]) for row in rows),
        "incomplete": sum(not all(row["values"]) for row in rows),
        "gate_values_checked": 2 * sum(len(row["values"]) for row in rows),
        "max_original_rows": max(row["variants"]["marked"]["rows"] for row in rows),
        "max_original_bands": max(row["variants"]["marked"]["bands"] for row in rows),
        "mismatches": 0,
        "seed": 182531 if extension else 182530,
    }
    Path(__file__).with_name("circuits-summary.json" if extension else "summary.json").write_text(
        json.dumps(summary, indent=2, sort_keys=True) + "\n"
    )
    print(json.dumps(summary, sort_keys=True))


if __name__ == "__main__":
    main()
