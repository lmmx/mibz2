#!/usr/bin/env python3
"""Illustrative discrete-time research-flow model, not a fit to mibz2 telemetry."""

from dataclasses import dataclass
import math
import random
import statistics as st

HORIZON = 480
LOOKAHEAD = 90
WIP_CAP = 3
AGENTS = 2


def idle_forecast(supply, horizon):
    """Single work-conserving server; (minutes until ready, service minutes)."""
    if supply is None or not math.isfinite(horizon) or horizon <= 0:
        return None
    if any(not all(math.isfinite(v) and v >= 0 for v in row) for row in supply):
        return None
    end = 0.0
    idle = 0.0
    for ready, duration in sorted(supply):
        if end >= horizon or ready >= horizon:
            break
        idle += max(0, ready - end)
        end = max(end, ready) + duration
    return idle + max(0, horizon - end)


def marginal_gap(supply, candidate, horizon=LOOKAHEAD):
    """Extra forecast covered minutes, conditional on readiness estimates."""
    a = idle_forecast(supply, horizon)
    if a is None or candidate is None:
        return None
    b = idle_forecast([*supply, candidate], horizon)
    return None if b is None else max(0.0, a - b)


@dataclass
class Job:
    arrival: int
    prep: int
    review: int
    ci: int
    run: int
    readback: int
    passes: bool
    phase: str = "future"
    start: int = 0
    end: int = 0
    ready: int = 0
    completed: int = 0


def workload(seed, scenario):
    r = random.Random(seed)
    jobs = []
    t = 0
    while t < HORIZON:
        slow = scenario == "slow-prep"
        fast = scenario == "hardware-bound"
        jobs.append(
            Job(
                t,
                r.randint(35, 65) if slow else r.randint(5, 15) if fast else r.randint(15, 35),
                r.randint(6, 12),
                r.randint(5, 12) if fast else r.randint(15, 30),
                r.randint(35, 50) if fast else r.randint(18, 32),
                r.randint(4, 10),
                r.random() < 0.55,
            )
        )
        if scenario == "burst":
            if len(jobs) >= 18:
                break
        else:
            t += (
                r.randint(50, 85)
                if scenario == "sparse"
                else r.randint(10, 20)
                if fast
                else r.randint(19, 32)
            )
    return jobs


def forecast(jobs, t, estimates):
    """One credit per chain. Waiting review is not yet committed supply."""
    p, r, c, h = estimates
    result = []
    for j in jobs:
        if j.phase == "running":
            result.append((0, max(1, h - (t - j.start))))
        elif j.phase == "ready":
            result.append((0, h))
        elif j.phase == "ci":
            result.append((max(1, c - (t - j.start)), h))
        elif j.phase == "reviewing":
            result.append((max(1, r - (t - j.start)) + c, h))
        elif j.phase == "preparing":
            result.append((max(1, p - (t - j.start)) + r + c, h))
    return result


def simulate(seed, scenario, policy, estimates=(25, 9, 23, 25), cap=WIP_CAP, lookahead=LOOKAHEAD):
    jobs = workload(seed, scenario)
    free = [0] * AGENTS
    busy = other = research = 0
    peak_ready = peak_wip = 0
    ready_area = wip_area = 0
    started = returned = 0
    pressure_choices = 0
    for t in range(HORIZON):
        for j in jobs:
            if j.phase == "future" and j.arrival <= t:
                j.phase = "idea"
            if j.phase in ("preparing", "reviewing", "ci", "running", "reading") and j.end <= t:
                if j.phase == "preparing":
                    j.phase = "review"
                elif j.phase == "reviewing":
                    j.phase, j.start, j.end = "ci", t, t + j.ci
                elif j.phase == "ci":
                    j.phase, j.ready = "ready", t
                elif j.phase == "running":
                    j.phase = "readback"
                    returned += 1
                else:
                    j.phase, j.completed = "done", t
        if not any(j.phase == "running" for j in jobs):
            queue = [j for j in jobs if j.phase == "ready"]
            if queue:
                j = min(queue, key=lambda x: (x.ready, x.arrival))
                j.phase, j.start, j.end = "running", t, t + j.run
                started += 1
        if any(j.phase == "running" for j in jobs):
            busy += 1
        for a in range(AGENTS):
            if free[a] > t:
                continue
            reading = [j for j in jobs if j.phase == "readback"]
            if reading:
                j = min(reading, key=lambda x: x.arrival)
                j.phase, j.start, j.end = "reading", t, t + j.readback
                free[a] = j.end
                research += min(j.readback, HORIZON - t)
                continue
            wip = sum(
                j.phase in ("preparing", "review", "reviewing", "ci", "ready", "running")
                for j in jobs
            )
            eligible = [j for j in jobs if j.phase == "review" or (j.phase == "idea" and wip < cap)]
            # Common base policy: choose shortest remaining route, oldest first on ties.
            eligible.sort(key=lambda j: (j.phase != "review", j.arrival))
            choose = None
            if eligible:
                empty = not any(j.phase in ("ready", "running") for j in jobs)
                if policy == "always" or (policy == "reactive" and empty):
                    choose = eligible[0]
                    pressure_choices += 1
                elif policy == "forecast":
                    p, r, c, h = estimates
                    supply = forecast(jobs, t, estimates)
                    scored = [
                        (
                            marginal_gap(
                                supply, (r + c + (p if j.phase == "idea" else 0), h), lookahead
                            ),
                            j,
                        )
                        for j in eligible
                    ]
                    score, candidate = max(
                        scored, key=lambda x: (x[0], x[1].phase == "review", -x[1].arrival)
                    )
                    if score > 0 or empty:
                        choose = candidate
                        pressure_choices += 1
                if choose is None and random.Random(f"{seed}:{t}:{a}").random() < 0.25:
                    choose = eligible[0]
            if choose is None:
                free[a] = t + 20
                other += min(20, HORIZON - t)
            else:
                duration = choose.prep if choose.phase == "idea" else choose.review
                choose.phase = "preparing" if choose.phase == "idea" else "reviewing"
                choose.start, choose.end = t, t + duration
                free[a] = choose.end
                research += min(duration, HORIZON - t)
        ready = sum(j.phase == "ready" for j in jobs)
        wip = sum(
            j.phase in ("preparing", "review", "reviewing", "ci", "ready", "running") for j in jobs
        )
        ready_area += ready
        wip_area += wip
        peak_ready = max(peak_ready, ready)
        peak_wip = max(peak_wip, wip)
    done = [j for j in jobs if j.phase == "done"]
    lead = [j.completed - j.arrival for j in done]
    # Restricted residence is observed for all arrivals, including unfinished work.
    residence = [(j.completed if j.phase == "done" else HORIZON) - j.arrival for j in jobs]
    return dict(
        occupancy=100 * busy / HORIZON,
        completed=len(done),
        accepted=sum(j.passes for j in done),
        lead=st.mean(lead) if lead else math.nan,
        residence=st.mean(residence),
        censored=len(jobs) - len(done),
        other=other,
        research=research,
        ready_mean=ready_area / HORIZON,
        peak_ready=peak_ready,
        peak_wip=peak_wip,
        started=started,
        returned=returned,
        pressure_choices=pressure_choices,
    )


def summarize(n=200):
    cols = (
        "occupancy",
        "completed",
        "accepted",
        "lead",
        "residence",
        "censored",
        "other",
        "research",
        "ready_mean",
        "peak_ready",
    )
    print("scenario,policy,cap,lookahead," + ",".join(cols))
    for scenario in ("balanced", "sparse", "burst", "slow-prep", "hardware-bound"):
        settings = (10, 9, 9, 42) if scenario == "hardware-bound" else (25, 9, 23, 25)
        for policy, cap, h, estimates in (
            ("reactive", 3, 90, settings),
            ("always", 3, 90, settings),
            ("forecast", 3, 90, settings),
            ("forecast", 5, 90, settings),
            ("always", 5, 90, settings),
            ("forecast", 5, 60, settings),
            ("forecast", 5, 90, (12, 5, 10, 15)),
        ):
            data = [simulate(seed, scenario, policy, estimates, cap, h) for seed in range(n)]
            label = policy + ("-optimistic" if estimates == (12, 5, 10, 15) else "")
            print(
                ",".join(
                    [scenario, label, str(cap), str(h)]
                    + [f"{st.mean(x[k] for x in data if math.isfinite(x[k])):.4f}" for k in cols]
                )
            )


if __name__ == "__main__":
    assert idle_forecast([(0, 20), (40, 20)], 90) == 50
    assert marginal_gap([(0, 20)], (40, 20), 90) == 20
    assert marginal_gap([(0, 100)], (40, 20), 90) == 0
    assert idle_forecast(None, 90) is None
    assert idle_forecast([(0, 20), (120, -5)], 90) is None
    summarize()
