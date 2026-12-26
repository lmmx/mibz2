#!/usr/bin/env python3
"""Bound activity outside the blocks without relying on the placement of individual counters."""

from collections import defaultdict
from dataclasses import dataclass
from itertools import product
from statistics import mean

import barrier
import context_time
from context_time import H, ledger


@dataclass(frozen=True)
class Coverage:
    """All raw inputs are ns. A can intersect the named brackets arbitrarily."""

    capacity: int
    enabled: int
    block: int
    other: int

    def __add__(self, rhs):
        """Coarsen a partition."""
        return Coverage(
            *(x + y for x, y in zip(vars(self).values(), vars(rhs).values(), strict=True))
        )

    def bounds(self, places=1, ppm=0):
        """Use an intentionally conservative upper denominator for the active fraction."""
        c, a, b, o = self.capacity, self.enabled, self.block, self.other
        assert 0 <= a <= c and 0 <= b <= b + o <= c
        eps = ppm / 1e6
        end = c + (500 * places if ppm else 0)
        low = a * (1 - eps)
        gap_upper = end - b * (1 - eps)
        return (
            gap_upper,
            max(0, low - b * (1 + eps)),
            max(0, low - end + o * (1 - eps)),
            end - low,
        )


def small():
    """Attain extrema for every small block/coordination partition and activity count."""
    checked = 0
    for n in range(1, 7):
        for cells in product("box", repeat=n):
            b, o = cells.count("b"), cells.count("o")
            extrema = [[n, n] for _ in range(n + 1)]
            for mask in product((0, 1), repeat=n):
                a = sum(mask)
                outside = sum(bit for k, bit in zip(cells, mask, strict=True) if k != "b")
                other = sum(bit for k, bit in zip(cells, mask, strict=True) if k == "o")
                extrema[a][0] = min(extrema[a][0], outside)
                extrema[a][1] = min(extrema[a][1], other)
                checked += 1
            for a, (outside, other) in enumerate(extrema):
                assert Coverage(n, a, b, o).bounds() == (n - b, outside, other, n - a)
    print("synthetic partitions and placements", checked)


def nesting():
    """Calibration, final reading and thread guard are inside the launcher's wall."""

    def ordered(code, markers):
        pos = 0
        for phrase in markers:
            pos = code.index(phrase, pos) + len(phrase)

    def harness(file):
        return ledger.blob(barrier.PIN, H + file).decode()

    context_time.source()
    ordered(
        harness("stage_counters.rs"),
        [
            "let t0 = Instant::now();",
            '"10t_direct" => {',
            "ThreadGuard::enter(Role::Main);",
            "mibz2::decode_parallel(&data, 10)",
            "if do_sha { Some(out) } else { None }",
            "let wall_s = t0.elapsed()",
        ],
    )
    ordered(
        harness("stage_perf.rs"),
        [
            "g.ctl(IOC_ENABLE)",
            "let s0 = st.read_all();",
            "last = st.read_all();",
            "st.empty_pmus[pi].add(&s0[pi], &last[pi]",
            "st.prev_snaps = last;",
            "fn finish(mut self)",
            "self.credit_current();",
            "g.ctl(IOC_DISABLE)",
            "st.depth += 1;",
            "st.depth -= 1;",
            "st.finish();",
        ],
    )
    ordered(
        ledger.blob(ledger.V33, "src/placed/contiguous.rs").decode(),
        [
            "fn candidates(",
            "std::thread::scope(",
            ".spawn_scoped(scope, move || scan(i))",
            "h.join().ok()??",
            "fn epoch<",
            "pool.worker(",
            "std::thread::scope(",
            ".spawn_scoped(scope, || run(decoder))",
            "run(primary)",
        ],
    )
    patch = harness("patch.py")
    assert "ThreadGuard::enter(if i == 0" in patch
    assert "ThreadGuard::enter(crate::stage_perf::Role::Worker)" in patch
    print("outer wall, scope ownership, shared calibration endpoint and finish checked")


def cover(row, name):
    """Split caller and background. The scanner and decode waves are sequential."""
    totals, spans, _, terms = context_time.check(row, name)
    assert spans == {"guarded": 19, "nonblock": 9571, "block": 9552, "other": 9581, "scan": 10}
    assert totals["guarded"]["w"] == 73263
    labels = [e["label"] for e in row["perf"]["pmus"][0]["events"]]

    def make(role, places):
        group = row["perf"]["roles"][role]
        record, _ = context_time.measure(role, group, labels)
        return Coverage(
            terms["cap"] // 10 * places,
            record["guarded"]["en"] + record["calibration"]["en"],
            record["block"]["ns"],
            record["other"]["ns"],
        )

    c = make("main", 1)
    w = make("worker", 9)
    assert (c + w).bounds()[0] == terms["gap"]
    return c, w


def emit(key, pts, ppm):
    """Sum bounds on common rows, then take ratios. Report means in worker-ms."""
    out = []
    for c, w in pts:
        whole = (c + w).bounds(10, ppm)
        caller, background = c.bounds(1, ppm), w.bounds(9, ppm)
        gap, active, other, idle = [x + y for x, y in zip(caller, background, strict=True)]
        assert abs(whole[0] - gap) < 0.01 and abs(whole[3] - idle) < 0.01
        assert active + 0.01 >= whole[1] and other + 0.01 >= whole[2]
        out.append([gap, active, caller[2], background[2], whole[1], whole[2], idle])
    means = [mean(r) for r in zip(*out, strict=True)]
    frac = means[1] / means[0]
    print(*key, ppm, *(f"{m / 1e6:.6f}" for m in means), f"{frac:.6f}")
    return frac, means[2], means[-1]


def main():
    """Verify, bound, and score all first-call ledger rows."""
    small()
    nesting()
    d = ledger.bundle("stage-counters-i9", "20261219T092746", barrier.PIN)
    assert d["decoder-pin.txt"].decode().strip() == ledger.V33
    assert ledger.DATA[ledger.X][2] in d["corpus.sha256"].decode()
    assert d["decoded-ref.sha256"].split()[0].decode() == ledger.SHA_OUTPUT
    print(
        "layout pass ppm gap_hi active_lo main_other_lo workers_other_lo pooled_lo pooled_other_lo inactive_hi fraction_lo"
    )
    for layout in ledger.BUILDS:
        pairs = {}
        for name in barrier.PASSES:
            rows = ledger.rows(d, f"stage_counters/{layout}-10t_direct-{name}.jsonl")
            ledger.check_grid(rows, 7, "rep")
            (first,) = [r for r in rows if not r["rep"]]
            pairs[name] = cover(first, name)
        forecasts = defaultdict(list)
        for ppm in (0, 100, 10000):
            for name, pair in pairs.items():
                f, other, idle = emit((layout, name), [pair], ppm)
                if not ppm:
                    forecasts["each_caller"].append(other > 5e6)
                    forecasts["each_packing"].append(idle < 80e6)
                if ppm == 100:
                    forecasts["each_35"].append(f > 0.35)
            f, _, _ = emit((layout, "mean"), list(pairs.values()), ppm)
            if not ppm:
                forecasts["mean_39"].append(f > 0.39)
            if ppm == 10000:
                forecasts["mean_10_not_39"].append(0.1 < f < 0.39)
        for k, decisions in sorted(forecasts.items()):
            print("forecast", layout, k, sum(decisions), "/", len(decisions))


if __name__ == "__main__":
    main()
