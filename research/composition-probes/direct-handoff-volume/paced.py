#!/usr/bin/env python3
"""Price the tail of the archived memory control without per-worker identities."""

from dataclasses import dataclass
from itertools import combinations_with_replacement, permutations, product
from pathlib import Path
from statistics import mean
import math
import sys

import dispatch
import dram

SCALE = 1 << 23
PACE = 4500
ROUND = 0.500001  # microseconds to either side, including floating point margin
MAPS = ["shared", "separate"]
STATES = ["fresh", "populated"]
RATES = [0, PACE]
FIELDS = ["T", "spin", "remaining", "skew", "after", "close"]
PROBE = dram.FT / "ft_probe.rs"


def check(root):
    """Recheck independent lengths and source markers, including the two CPU clocks."""
    rows = dispatch.sources()[0]
    dispatch.read_contract(root, rows)
    lens = [int(z["out_bytes"]) for z in rows if int(z["is_open"])]
    assert lens * 4 == dram.sources()
    source = PROBE.read_text()
    i = 0
    for step in [
        "out.push(read_u32",
        "wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40",
        "(h as f64 / (1u64 << 23) as f64) - 1.0",
        "t.elapsed().as_nanos() as f64 >= ns",
        "(0..x).flat_map(|_| lens.iter().copied())",
        "let wk = k % w;",
        "segs[k % w].push",
        "l.div_ceil(4096)",
        "pin(cpu_i);",
        "ready.fetch_add",
        "go.load(Ordering::Acquire)",
        "let t0 = *t0_cell",
        "let a = ru(1);",
        "pace_ns * pages_of(sg.len) as f64 * (1.0 + 0.15 * jitter(sg.k))",
        "let t = Instant::now();",
        "spin_ns(ns);",
        "spin_us += t.elapsed()",
        "std::ptr::copy_nonoverlapping",
        "let end = t0.elapsed()",
        "let b = ru(1);",
        "let rb = ru(0);",
        "let t0 = Instant::now();",
        "t0_cell.set(t0)",
        "go.store(true, Ordering::Release)",
        "hs.into_iter().map(|h| h.join().unwrap())",
        "let wall = t0.elapsed()",
        "let ra = ru(0);",
        "outs.sort_by(|a, b| a.end_us",
        'format!("{:.0}", o.end_us)',
        "{wall_us:.0}",
        r"worker_end_us\":[{}]",
        r"spin_us\":{:.0}",
    ]:
        i = source.index(step, i) + len(step)
    assert len(lens) == 233
    print("one copy", len(lens), "segments, bytes min max", sum(lens), min(lens), max(lens))
    pages = [(length + 4095) // 4096 for length in lens]
    print("pages per segment", min(pages), max(pages))
    return pages


def weight(k):
    """Requested nanoseconds per page times SCALE, exactly, prior to f64 rounding."""
    h = (k * 0x9E3779B97F4A7C15 & ((1 << 64) - 1)) >> 40
    return PACE * SCALE + 675 * (h - SCALE)


def floor_charge(k, p):
    """Integer lower bound on the timed spin, checking the actual Rust f64 request."""
    j = (weight(k) - PACE * SCALE) / (675 * SCALE)
    ns = float(PACE) * p * (1.0 + 0.15 * j)
    assert math.floor(weight(k) * p / SCALE) <= math.ceil(ns)
    return math.ceil(ns)


def required(pages, w):
    """Sum the integer spin thresholds for one possible length order, in ns."""
    q = [0] * w
    for k, p in enumerate(pages * 4):
        q[k % w] += floor_charge(k, p)
    return q


@dataclass(frozen=True)
class Bounds:
    """Lowest total and highest individual requested time, in microseconds."""

    least: float
    peak: float

    def cap(self, w, spin):
        """Allow all unassigned overrun (including rounding) on the final writer."""
        if w == 1 or spin == 0:
            return 0.0
        return self.peak - self.least + (1 - 1 / w) * (spin + ROUND)


def price(pages, w):
    """Rearrangement with one common permutation across the four passes."""
    n = len(pages)
    weights = [[0] * n for _ in range(w)]
    for k in range(n * 4):
        weights[k % w][k % n] += weight(k)
    p = sorted(pages)

    def dot(v, rev=False):
        return sum(a * b for a, b in zip(p, sorted(v, reverse=rev), strict=True))

    # Rounding the total down by 1 ns per segment is sufficient for every
    # tested (k, p). A ceiling of each threshold costs at most 1 ns as well.
    for k, size in product(range(n * 4), set(pages)):
        err = floor_charge(k, size) * SCALE - weight(k) * size
        assert -SCALE <= err <= SCALE
    low = dot(list(map(sum, zip(*weights, strict=True))), True) / SCALE - 4 * n
    high = max(map(dot, weights)) / SCALE + math.ceil(4 * n / w)
    if len(set(pages)) == 1:
        # In this special case the thresholds themselves are permutation-invariant.
        q = required(pages, w)
        assert low <= sum(q) and max(q) <= high
        low, high = sum(q), max(q)
    return Bounds(low / 1000, high / 1000)


def trials():
    """Exhaustively vary identity, repeated lengths and distributions of small delays."""
    cases = assignments = 0
    for n in range(1, 5):
        for sizes in combinations_with_replacement([1, 2, 5], n):
            for w in range(1, 4):
                lim = price(sizes, w)
                for seq in sorted(set(permutations(sizes))):
                    costs = required(seq, w)
                    assert lim.least <= sum(costs) / 1000 and max(costs) / 1000 <= lim.peak
                    assignments += 1
                    for d in product((0, 500, 1500), repeat=w):
                        spin = [a + b for a, b in zip(costs, d, strict=True)]
                        s = round(sum(spin) / 1000)
                        cap = lim.cap(w, s)
                        assert (max(spin) - mean(spin)) / 1000 <= cap + 1e-8
                        for extra in product((0, 500, 22000), repeat=w):
                            true = [a + b for a, b in zip(spin, extra, strict=True)]
                            e = [round(v / 1000) for v in true]
                            lo = max(e) - mean(e) - 2 * ROUND * (1 - 1 / w) - cap
                            assert lo <= (extra[true.index(max(true))] - mean(extra)) / 1000 + 1e-8
                            cases += 1
    print(assignments, "assignments", cases, "skew inequalities")


def split(z, w, rate, lim):
    """Return microseconds, retaining signed disagreements in worker microseconds."""
    end, s, t = z["worker_end_us"], z["spin_us"], z["wall_us"]
    assert all(type(i) is int for i in [s, t, *end])
    assert len(end) == w and sorted(end) == end and 0 < end[0] <= end[-1] <= t
    assert rate == z["pace_ns"] and z["w"] == w
    assert 0 <= s <= sum(end)
    if rate:
        assert s + ROUND >= lim.least
    else:
        assert s == 0
    spread = max(end) - mean(end)
    row = (t, s / w, (sum(end) - s) / w, spread, t - max(end))
    assert abs(t - sum(row[1:])) < 1e-7
    worker = sum(end) - z["worker_ut_us"] - z["worker_st_us"]
    process = w * t - z["ut_us"] - z["st_us"]
    charge = lim.cap(w, s)
    assert charge >= 0
    forced = spread - 2 * ROUND * (1 - 1 / w) - charge
    return (*row, spread + row[4], worker, process, charge, forced)


def show(label, *numbers):
    """Express the ledger and contrasts in milliseconds."""
    print(label, *(f"{n / 1000:.6f}" for n in numbers))


def overview(label, rr):
    """Report mean charges, signed usage ranges and violations of strict zero."""
    assert len(rr) == 7
    avg = tuple(map(mean, zip(*rr, strict=True)))
    work, proc = (list(v) for v in list(zip(*rr, strict=True))[6:8])
    show("mean " + label, *avg, min(work), max(work), min(proc), max(proc))
    print(
        "sign",
        label,
        sum(x < 0 for x in work),
        sum(x < 0 for x in proc),
        sum(r[-1] > 0 for r in rr),
    )
    return avg


def contrast(label, aa, bb, factor=1):
    """Use paired repetition labels. No sample from a PMU invocation enters here."""
    diff = [
        [x - factor * y for x, y in zip(a[:6], b[:6], strict=True)]
        for a, b in zip(aa, bb, strict=True)
    ]
    assert len(diff) == 7
    for row in diff:
        assert abs(row[0] - sum(row[1:5])) < 1e-7
    cols = list(zip(*diff, strict=True))
    avg = list(map(mean, cols))
    show("delta " + label, *avg, *(f(c) for c in cols for f in (min, max)))
    print("fraction", label, f"{avg[2] / avg[0]:.6f}", "wall_positive", sum(x > 0 for x in cols[0]))


def main(root):
    """Use the four-page-list hypothesis only for the pace ceiling."""
    trials()
    p = check(root)
    d, _ = dram.records()
    data = {}
    print(
        "units ms. means",
        *FIELDS,
        "E-worker W*T-process cap conservative",
        "worker_min worker_max process_min process_max",
    )
    print("sign = negative worker/negative process/positive excess counts")
    for w in dram.SWEEP:
        lim = price(p, w)
        print("nominal_us", w, lim.least, lim.peak, lim.peak - lim.least / w)
        for m, state, r in product(MAPS, STATES, RATES):
            z = d.t[dram.old.cell(w, m, state, r)]
            rr = [split(x, w, r, lim) for x in z]
            data[w, m, state, r] = rr
            overview(f"{w} {m} {state} {r}", rr)
    print("detail rep", *FIELDS, "E-worker W*T-process cap conservative")
    for (w, m, state, r), rr in data.items():
        if w == 10:
            for rep, row in enumerate(rr):
                show(f"ten {m} {state} {r} {rep}", *row)
    assert len(data) == 48
    for idx, what in ((6, "E-worker"), (7, "W*T-process")):
        q = [row[idx] for rr in data.values() for row in rr]
        assert len(q) == 336
        show(
            f"usage {what} negatives={sum(x < 0 for x in q)} min mean max", min(q), mean(q), max(q)
        )
    print("deltas", *FIELDS, "min/max of each in same order, signed")
    for w, m, r in product(dram.SWEEP, MAPS, RATES):
        contrast(f"fresh-paid {w} {m} {r}", data[w, m, STATES[0], r], data[w, m, STATES[1], r])
    for smaller, m, state, r in product([1, 8], MAPS, STATES, RATES):
        contrast(
            f"{smaller}-to-10 {m} {state} {r}",
            data[10, m, state, r],
            data[smaller, m, state, r],
            smaller / 10,
        )


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
