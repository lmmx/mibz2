"""Standalone cross-check of all service forecasts from archived numeric tasks."""

import csv
import gzip
from collections import defaultdict, deque
from math import isclose

from price import BASE, CAL, CASES, FRACTION, FREQ, OUT, PRICES, TARGET, W, eligible, geometry
from record import D, read


def simulate(jobs):
    """Play calibrated tasks in admission order with stable time ties."""
    # Use a small list sorted by time, breaking ties with insertion order.
    # Track unused worker time directly, including jobs with zero-duration submission.
    clock = 0
    completed = 0
    next_i = cursor = direct = 0
    idle = [0.0, 0.0]
    held = [False] * len(jobs)
    ready = deque()
    events = []
    serial = 0
    peak = 0

    def later(dt, i, action):
        nonlocal serial
        assert dt >= 0
        serial += 1
        events.append((clock + dt, serial, i, action))

    while completed < len(jobs):
        while len(events) < W:
            if ready:
                i = ready.popleft()
                later(jobs[i][3], i, "end")
            elif next_i < min(len(jobs), cursor + 4 * W):
                i = next_i
                next_i += 1
                peak = max(peak, next_i - cursor)
                later(jobs[i][1], i, "try" if jobs[i][0] else "queue")
            else:
                break
        assert events
        idle_workers = W - len(events)
        event = min(events)
        events.remove(event)
        t, _, i, action = event
        idle[next_i == len(jobs)] += (t - clock) * idle_workers / W
        clock = t
        if action == "try":
            if cursor == i:
                cursor += 1
                direct += 1
                later(jobs[i][2] + jobs[i][3], i, "end")
            else:
                assert cursor < i
                later(jobs[i][2], i, "queue")
        elif action == "end":
            completed += 1
            last = i
        else:
            assert action == "queue" and cursor <= i
            held[i] = True
        while cursor < len(jobs) and held[cursor]:
            ready.append(cursor)
            cursor += 1
    assert cursor == next_i == completed and not ready and not events
    work = sum(sum(z[1:4]) for z in jobs)
    assert isclose(work / W + sum(idle), clock, abs_tol=1e-7)
    return dict(
        work=work, wall=clock, window=idle[0], tail=idle[1], last=last, peak=peak, direct=direct
    )


def key(r):
    """Identify a baseline by VM phase, layout and service weighting."""
    return r["phase"], r["layout"], r["shape"]


def check():
    """Compare independently reconstructed schedules with every forecast row."""
    shapes = defaultdict(list)
    geo = geometry("wikidata-x4")
    with gzip.open(D / "service.tsv.gz", "rt") as f:
        for x in csv.DictReader(f, delimiter="\t"):
            i = int(x["place"])
            assert len(shapes[key(x)]) == i and int(x["rank"]) == (i in geo)
            shapes[key(x)].append(
                (
                    int(x["rank"]),
                    *[
                        float(x[k])
                        for k in ("pre", "follow", "write", "induction", "wire", "short")
                    ],
                )
            )
    assert len(shapes) == 12 and all(len(b) == 1724 for b in shapes.values())
    initial = {k: simulate(z) for k, z in shapes.items()}
    scan = CAL["stages"]["magic_scan"]["cpu_ms"]
    assert all(isclose(x["work"] + scan, CAL["cpu_ms"], abs_tol=1e-6) for x in initial.values())
    assert sum(x["wall"] + scan / W <= BASE for x in initial.values()) == 9
    cases = set()
    for r in read(D / "replay.tsv"):
        k = key(r)
        base = initial[k]
        name, price, late = r["form"], r["price"], int(r["late"])
        assert name in CASES and late in (0, 1)
        cases.add((k, name, price, late))
        c, u, g, d, b, h = PRICES[price]
        jobs = []
        for i, (rank, pre, walk, post, ind, wire, short) in enumerate(shapes[k]):
            if rank and eligible(geo[i], name):
                x = geo[i]
                m = x["m"]
                n = x["crossings"]
                pre = (
                    pre
                    - ind
                    - wire
                    + (u * x["strips"] + g * x["groups"] + d * n + h * x["steps"]) / FREQ
                )
                walk = (m + n * (name == "separate")) * c / FREQ
                post = post - short * (m - n) / m + b * m / FREQ
                if late:
                    pre += walk
                    walk = 0
            jobs.append((rank, pre, walk, post))
        cost = simulate(jobs)
        gain = base["wall"] - cost["wall"]
        delta = gain * FRACTION if gain > 0 else gain
        gross = base["work"] - cost["work"]
        values = dict(
            compatible=int(base["wall"] + scan / W <= BASE),
            baseline=base["wall"],
            residual=BASE - base["wall"] - scan / W,
            old_direct=base["direct"],
            old_window=base["window"],
            old_tail=base["tail"],
            gross_ms=gross,
            ideal_ms=gross / W,
            raw_ms=gain,
            adjusted_ms=delta,
            raw_wall=BASE - gain,
            adjusted_wall=BASE - delta,
            raw_gbs=OUT / 1e6 / (BASE - gain),
            adjusted_gbs=OUT / 1e6 / (BASE - delta),
            at_target=int(BASE - delta <= TARGET),
            replay_wall=cost["wall"],
        )
        for metric in ("direct", "window", "tail", "last", "peak"):
            values[metric] = cost[metric]
        assert len(values) + 6 == len(r)
        for label, v in values.items():
            assert abs(v - float(r[label])) < 1e-7, (r, label, v)
    assert len(cases) == 192
    print(
        "Checked 20688 numeric baseline jobs and every field of 192 forecasts with an independent event list."
    )


if __name__ == "__main__":
    check()
