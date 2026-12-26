#!/usr/bin/env python3
"""Replay the shipped plan/finish order at fixed charges. No elapsed measurements."""

import argparse
import csv
from dataclasses import dataclass
import hashlib
import heapq
import itertools
import math
from pathlib import Path
import random
from statistics import median
import sys

from stage import BASE, HERE, ROOT
import ledger as l

MAP = ROOT / "research/cost-map"
sys.path.insert(0, str(MAP))
from plan import CostPlanner  # noqa: E402

PLACED = "src/placed.rs"
POOL = "src/placed/contiguous.rs"
COSTS = "research/cost-map/results/block-costs.tsv"
PRICES = "research/cost-map/results/release-prices.json"
PINS = {
    PLACED: "1da176eb0afa20485438d67a7ab68dd905e7af10",
    POOL: "c550245c91f654cdf368451823ca5d5e38a87655",
    "src/placed/contiguous/budget.rs": "db4f2038e5f9bc6062df5c76ba879b89d07f204d",
    "src/pooled.rs": "2b476371e973c682fe50b4de4eacea905c28f3c8",
    COSTS: "80e1cb77385aa7e7169e30c502b24c979d018e55",
    PRICES: "af0ded398775450497a57fa9019b2cbab0c8971a",
    "research/cost-map/results/i9-stage-counters.json": "6af07eca82f504d6599d2d7194129a702d87dd92",
    "research/cost-map/plan.py": "1e51dd134527a916fc9ee6be0e10a17cf18f0fe7",
}
PLAN = "huffman_scan mtf_rle2 pass1 elim_construct elimination elim_seal wiring chase_or_walk fallback_bwt rle1".split()
FINISH = ["spelling", "crc"]
SHAPES = ("priced", "spells", "2us", "plan80", "plan120")
N = 431


def sources():
    for name, blob in PINS.items():
        raw = (ROOT / name).read_bytes()
        assert hashlib.sha1(b"blob " + str(len(raw)).encode() + b"\0" + raw).hexdigest() == blob, (
            name
        )
        assert l.blob(BASE, name) == raw
    assert "pub const WINDOW_PER_WORKER: usize = 4;" in (ROOT / PLACED).read_text()
    impl = (ROOT / POOL).read_text()
    start = impl.index("fn take(&self)")
    for key in (
        "let i = st.front;",
        "st.pending[i].is_some()",
        "st.front += 1;",
        "return Some(Work::Finish",
        "st.next - i < self.window",
        "st.next += 1;",
        "return Some(Work::Plan",
        "self.moved.wait(st)",
        "st.pending[i] = Some(buf);",
        "window: self.decoders.len() * WINDOW_PER_WORKER",
    ):
        start = impl.index(key, start) + len(key)
    rows = list(csv.DictReader((ROOT / COSTS).read_text().splitlines(), delimiter="\t"))
    assert [int(x["block"]) for x in rows] == list(range(N))
    assert sum(int(x["is_open"]) for x in rows) == 233
    cm = CostPlanner(release="0.5.35")
    tbl = cm._base_stage_table("10t_direct")
    assert set(tbl) == set(PLAN + FINISH + ["other_overhead", "magic_scan"])
    unit = {k: tbl[k]["unit_key"] for k in PLAN + FINISH}
    for k in {*unit.values(), "long_spells"}:
        assert sum(int(x[k.removesuffix("_all")]) for x in rows) * 4 == cm.c4[k], k
    assert cm.c4["out_bytes_all"] == l.DATA[l.X][1]
    return rows, cm, tbl


def initial(name, actual):
    """Check the one-epoch premise independently from the ordered thread records."""
    data = (ROOT / "corpora" / (name + ".bz2")).read_bytes()
    size, length, digest, *_ = l.DATA[name]
    assert len(data) == size and hashlib.sha256(data).hexdigest() == digest
    assert all(int(row["level"]) == 9 for row in actual)
    bits = [int(row["bit"]) for row in actual]
    eof = len(data) * 8
    assert bits[0] == 32 and bits[-1] < eof

    def header(bit):
        if bit < 32 or bit % 8:
            return False
        i = bit // 8
        return data[i - 4 : i - 1] == b"BZh" and data[i - 1] in b"123456789"

    weight = cap = 0
    for start, end in zip(bits, bits[1:] + [eof], strict=True):
        assert start < end
        estimate = 4 if header(start) and (end == eof or header(end)) else 24
        charge = min(1 << 20, ((end - start + 7) // 8) * estimate)
        cap += charge
        weight += min(charge, 900_000)
    cap = min(cap, 24 * len(data))
    assert eof <= weight and sum(int(row["len"]) for row in actual) == length <= cap
    print(name, "initial bytes", cap, "eof bits", eof, "weight", weight, "cap workers", 10)


def read_contract(scratch, rows):
    """Match the previously measured shapes; no per-input offsets are exported."""
    for n, name in ((1, l.W), (4, l.X)):
        table = (HERE / "results-S/blocks.txt").read_text().splitlines()
        header = next(x for x in table if x.startswith(f"blocks {name} "))
        peer = (scratch / "out/blocks-default" / f"{name}-base").read_bytes()
        assert hashlib.sha256(peer).hexdigest() == header.split()[6]
        actual = list(csv.DictReader(peer.decode().splitlines(), delimiter=" "))
        assert len(actual) == N * n
        initial(name, actual)
        for i, (a, b) in enumerate(zip(rows * n, actual, strict=True)):
            assert int(b["block"]) == i and int(a["out_bytes"]) == int(b["len"])
            assert bool(int(a["is_open"])) == (b["route"] == "program")
        # Check the public-width one-epoch record via the separately audited T pair.
        for req in (1, 8, 10, 20) if n == 4 else (10,):
            line = next(
                x
                for x in (HERE / "results-T/default.txt").read_text().splitlines()
                if x.startswith(f"verified default {name} base {req} ")
            )
            w = min(10, req)
            assert list(map(int, line.split()[4:8])) == [req, w, w, 1]
            assert list(map(int, line.split()[-2:])) == [N * n, l.DATA[name][1]]
    print("Both input shapes matched the block certificates. x4 at ten verified one epoch.")


def prices(rows, cm, tbl, shape):
    jobs = []
    for row in rows:
        price = {
            k: float(tbl[k]["ns"]) * int(row[tbl[k]["unit_key"].removesuffix("_all")])
            for k in PLAN + FINISH
        }
        p = sum(price[k] for k in PLAN)
        f = sum(price[k] for k in FINISH)
        if shape == "spells":
            f += price["rle1"]
            p -= price["rle1"]
            weighted = (
                tbl["spelling"]["ns"] * cm.c4["m"] * int(row["long_spells"]) / cm.c4["long_spells"]
            )
            f += 0.4 * (weighted - price["spelling"])
        elif shape == "2us":
            p += 2000
            f += 2000
        elif shape in {"plan80", "plan120"}:
            p *= int(shape[4:]) / 100
        else:
            assert shape == "priced"
        jobs.append((max(1, round(p)), max(1, round(f)), int(row["out_bytes"])))
    return jobs


@dataclass(frozen=True)
class Trial:
    w: int
    end: int
    early: int
    plans: int
    drains: int
    peak: int
    pending: int
    bound: int

    def loss(self):
        return (self.early + self.plans + self.drains) / (self.w * 1e6)

    def row(self):
        d = self.w * 1e6
        return (
            self.end / 1e6,
            self.early / d,
            self.plans / d,
            self.drains / d,
            self.loss(),
            self.bound / d,
            self.peak,
            self.pending,
        )


def replay(jobs, w):
    """Next-event simulation with batched completion, ordered output and a bounded issuing window."""
    n = len(jobs)
    assert 0 < w <= n
    now = front = issued = complete = finished = prefix = 0
    peak = queued = 0
    losses = [0, 0, 0]
    pending = set()
    heap = []
    plan_at = []
    finish_at = []
    a = r = last_finish_issue = None
    while True:
        while len(heap) < w and front < n:
            if front in pending:
                i, kind = front, 1
                front += 1
                pending.remove(i)
                prefix += jobs[i][2]
                finish_at.append(now)
                last_finish_issue = now
            elif issued < n and issued - front < 4 * w:
                i, kind = issued, 0
                issued += 1
                plan_at.append(now)
                peak = max(peak, issued - front)
                if issued == n:
                    a = now
            else:
                break
            heapq.heappush(heap, (now + jobs[i][kind], i, kind))
        assert 0 <= front <= issued <= n and issued - front <= 4 * w
        if not heap:
            break
        t = heap[0][0]
        assert t > now
        if len(heap) < w:
            phase = 0 if issued < n else 1 if complete < n else 2
            if phase == 0:
                assert issued - front == 4 * w and front not in pending
            if phase == 2:
                assert front == n
            losses[phase] += (t - now) * (w - len(heap))
        now = t
        while heap and heap[0][0] == now:
            _, i, kind = heapq.heappop(heap)
            if kind == 0:
                assert i >= front and i not in pending
                pending.add(i)
                complete += 1
                if complete == n:
                    r = now
            else:
                assert i < front
                finished += 1
        queued = max(queued, len(pending))
    assert issued == front == complete == finished == n and not pending
    assert prefix == sum(job[2] for job in jobs)
    pmax = max(p for p, _, _ in jobs)
    fmax = max(f for _, f, _ in jobs)
    assert 0 <= r - a <= pmax and now - last_finish_issue <= fmax
    assert losses[1] <= (w - 1) * (r - a) and losses[2] <= (w - 1) * (now - last_finish_issue)
    assert w * now == sum(p + f for p, f, _ in jobs) + sum(losses)
    check(jobs, w, plan_at, finish_at, a, r, now, losses, prefix)
    return Trial(w, now, *losses, peak, queued, (w - 1) * (pmax + fmax))


def check(jobs, w, plan_at, finish_at, a, r, end, losses, prefix):
    """Separate start-order recurrence using available times and prior plan due dates only."""
    free = [0] * w
    ready = []
    next_finish = last = offset = 0
    n = len(jobs)
    area = [0, 0, 0]
    # No event heap or pending set. Integrate occupied time by clipping each assigned interval.
    while next_finish < n:
        start = max(last, free[0])
        next_plan = len(ready)
        may_plan = next_plan < n and next_plan - next_finish < 4 * w
        if may_plan and (next_finish == next_plan or ready[next_finish] > start):
            assert plan_at[next_plan] == start
            stop = start + jobs[next_plan][0]
            ready.append(stop)
        else:
            assert next_finish < next_plan
            start = max(start, ready[next_finish])
            assert finish_at[next_finish] == start
            stop = start + jobs[next_finish][1]
            nxt = offset + jobs[next_finish][2]
            assert offset <= nxt <= prefix
            offset = nxt
            next_finish += 1
        last = start
        heapq.heapreplace(free, stop)
        # Cumulative occupancy before A and before R, then the final finishes.
        area[0] += max(0, min(stop, a) - start)
        area[1] += max(0, min(stop, r) - max(start, a))
        area[2] += max(0, stop - max(start, r))
    assert max(free) == end and max(ready) == r and offset == prefix and plan_at[-1] == a
    assert losses == [w * a - area[0], w * (r - a) - area[1], w * (end - r) - area[2]]


def fixtures():
    for w in (1, 2, 3, 10):
        z = replay([(3, 2, 1)] * w, w)
        assert z.loss() == 0 and z.end == 5
    hole = replay([(100, 1, 3)] + [(1, 1, 1)] * 9, 2)
    assert hole.early == 93 and hole.peak == 8
    drain = replay([(1, 3, 2), (2, 10, 3)], 2)
    # First finish starts while plan 1 is running. The last finish begins before the first ends.
    assert drain.end == 12 and (drain.early, drain.plans, drain.drains) == (0, 0, 8)
    gen = random.Random(601)
    for w in range(1, 11):
        for _ in range(50):
            jobs = [
                (gen.randint(1, 15), gen.randint(1, 14), gen.randint(1, 10))
                for _ in range(gen.randint(w, 150))
            ]
            replay(jobs, w)
    print("Synthetic cases and 500 deterministic cross-checks passed.")


def line(*args):
    print(*(f"{v:.6f}" if isinstance(v, float) else v for v in args))


def distribution(label, seq):
    values = sorted(seq)
    line(
        label,
        len(values),
        min(values),
        median(values),
        values[math.ceil(0.95 * len(values)) - 1],
        max(values),
    )


def stress(jobs, rows, base):
    rng = random.Random(261226)
    jitter = []
    for _ in range(64):
        alt = [
            (
                max(1, round(p * rng.uniform(0.7, 1.3))),
                max(1, round(f * rng.uniform(0.7, 1.3))),
                length,
            )
            for p, f, length in jobs
        ]
        jitter.append(replay(alt, 10))
    print("x4 10 places ms. distribution n min median p95_nearest_rank max")
    for i, key in enumerate(
        ["end", "early", "plans", "drains", "total", "bound", "peak", "pending"]
    ):
        distribution("jitter_" + key, (t.row()[i] for t in jitter))
    totals = sorted(x.loss() for x in jitter)
    p95 = totals[math.ceil(0.95 * len(totals)) - 1]
    line("jitter_p95_lt_2", p95 < 2, "n_ge_2", sum(v >= 2 for v in totals))
    opened = [i for i, row in enumerate(rows * 4) if int(row["is_open"])]
    assert len(opened) == 4 * 233
    for delay in [2_000_000, 5_000_000]:
        # Charge the delayed worker's entire added residence once. The rest is idle change.
        x = []
        for i in opened:
            alt = jobs.copy()
            p, f, length = alt[i]
            alt[i] = (p + delay, f, length)
            t = replay(alt, 10)
            delta = t.end - base.end
            extra = t.early + t.plans + t.drains - base.early - base.plans - base.drains
            assert 10 * delta == delay + extra
            x.append(
                (delta / 1e6, extra / 1e7, t.early / 1e7, (t.plans + t.drains) / 1e7, t.loss())
            )
        line("pulse_ms", delay / 1e6, "series", "n", "min", "median", "p95_nearest_rank", "max")
        for key, vs in zip(
            ["change_end", "change_idle", "early", "tail", "total"],
            zip(*x, strict=True),
            strict=True,
        ):
            distribution(key, vs)
        line(
            "pulse_n_early_gt_2", sum(t[2] > 2 for t in x), "n_tail_gt_2", sum(t[3] > 2 for t in x)
        )
        line("last_open", opened[-1], *x[-1], "tail_gt_median", x[-1][3] > median(t[3] for t in x))
        for col, title in [(2, "early"), (3, "tail"), (1, "extra")]:
            j = max(range(len(x)), key=lambda i: x[i][col])
            line("max_" + title, opened[j], *x[j])
    return p95


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "scratch", type=Path, help="out/blocks-default from the previous validation"
    )
    args = parser.parse_args()
    assert __debug__
    fixtures()
    rows, cm, tbl = sources()
    read_contract(args.scratch, rows)
    base = prices(rows, cm, tbl, "priced") * 4
    line(
        "x4 ns summed_plan summed_finish longest_plan longest_finish",
        sum(p for p, _, _ in base),
        sum(f for _, f, _ in base),
        max(p for p, _, _ in base),
        max(f for _, f, _ in base),
    )
    trials = {}
    print(
        "shape copies request W end_ms early_ms final_plan_ms drain_ms total_ms tail_bound_ms peak pending"
    )
    for shape, n, req in itertools.product(SHAPES, (1, 4), (1, 8, 10, 20)):
        jobs = prices(rows, cm, tbl, shape) * n
        w = min(10, req)
        result = replay(jobs, w)
        trials[shape, n, req] = result
        line(shape, n, req, w, *result.row())
        if req == 20:
            assert result == trials[shape, n, 10]
    t = trials["priced", 4, 10]
    line(
        "priced x4 10",
        "early_lt_.20",
        t.early / 1e7 < 0.2,
        "tail_in_.2_1.4",
        0.2 <= (t.plans + t.drains) / 1e7 <= 1.4,
        "total_lt_1.5",
        t.loss() < 1.5,
        "peak_ge_15",
        t.peak >= 15,
    )
    one = max(t.loss() for (_, _, req), t in trials.items() if req == 1)
    fixed = max(t.loss() for (_, n, req), t in trials.items() if n == 4 and req == 10)
    all_widths = max(t.loss() for (_, n, _), t in trials.items() if n == 4)
    line("one_max_eq_0", one == 0, "x4_10_max", fixed, "x4_any_max", all_widths)
    p95 = stress(base, rows, t)
    line("all_x4_deterministic_and_10_jitter_p95_lt_2", max(all_widths, p95) < 2)


if __name__ == "__main__":
    main()
