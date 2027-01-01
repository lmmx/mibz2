"""Finite-server event replay. Times in ms, capacities and output sizes in bytes."""
from collections import Counter
from dataclasses import dataclass, replace
from math import isfinite


@dataclass(frozen=True)
class Block:
    scan: float
    work: float
    call: float
    size: int
    chunk: int = 0  # last required chunk (1-based), 0 for preloaded historical rows


def change(blocks, arm):
    """Controlled CPU demands, identical to the dose contract, not measured outcomes."""
    if arm not in ("control", "worker", "scan", "consumer", "joint", "narrow", "straggler"):
        raise ValueError(arm)
    return [replace(b, scan=b.scan + (0.65 if arm in ("scan", "joint") else 0),
                    work=b.work + (1 if arm in ("worker", "joint") else
                                   8 if arm == "straggler" and i % 16 == 0 else 0),
                    call=b.call + (1.35 if arm == "consumer" else 0))
            for i, b in enumerate(blocks)]


def baselines(blocks, workers, cores, feed=(), fixed=0):
    s, w, c = (sum(getattr(b, role) for b in blocks) for role in ("scan", "work", "call"))
    f = sum(feed)
    return {"add": fixed + f + s + w / workers + c,
            "max": fixed + max(f, s, w / workers, c, (s + w + c + f) / cores)}


def replay(blocks, workers, cores, slots=None, cap=12 << 20, feed=(), fixed=0, detail=False):
    """Reschedule all events. Runnable tasks share cores equally when oversubscribed.

    A server freed by an event can immediately start another job. The parent
    pointer records the last binding dependency, including indirect backpressure.
    The path partitions realized span, not a derivative under changed ordering.
    """
    n = len(blocks)
    slots = workers * 4 if slots is None else slots
    if not n or min(workers, cores, slots) <= 0 or slots < workers or cap < 0:
        raise ValueError("invalid capacity")
    for b in blocks:
        if not 0 <= b.chunk <= len(feed) or b.size < 0:
            raise ValueError("invalid block")
        if any(t < 0 or not isfinite(t) for t in (b.scan, b.work, b.call)):
            raise ValueError("invalid service")
    if any(t < 0 or not isfinite(t) for t in (*feed, fixed)):
        raise ValueError("invalid cost")

    now = 0.0
    issue = job = take = sent = received = held = 0
    ready = set()
    active = {}  # server -> [remaining CPU, block, start, enabling event, demand]
    available = list(range(workers))
    marks = [{} for _ in blocks]
    path = []
    totals = Counter()
    peaks = Counter()
    gate = -1
    finished = 0
    floor = workers + 2
    parent = -1

    def start(server, i, duration):
        active[server] = [duration, i, now, parent, duration]

    while finished < n:
        # Stable completion order for ties. All-zero work is legal in a deletion oracle.
        if "call" not in active and take in ready:
            held -= blocks[take].size
            ready.remove(take)
            marks[take]["take"] = now
            if now > (marks[take - 1]["end"] if take else 0):
                gate = take
            start("call", take, blocks[take].call)
            take += 1

        if "feed" not in active and sent < len(feed) and sent - received < 2:
            start("feed", sent, feed[sent])

        slot_full = issue - take >= slots
        byte_full = held >= cap and issue - take >= floor
        scan_free = "scan" not in active and issue < n
        if scan_free and not (slot_full or byte_full):
            # Each compressed chunk becomes consumable after the feeder supplies it.
            received = max(received, min(sent, blocks[issue].chunk))
            if received >= blocks[issue].chunk:
                marks[issue]["scan"] = now
                start("scan", issue, blocks[issue].scan)

        # At a binding byte gate all subsequent FIFO jobs are also outside
        # the progress floor. Count reserved-but-parked servers separately.
        while available and job < issue and (held < cap or job - take < floor):
            worker = available.pop()
            marks[job].update(start=now, worker=worker)
            start(worker, job, blocks[job].work)
            job += 1

        if not active:
            raise RuntimeError("deadlock")
        server = min(active, key=lambda k: active[k][0])
        step = active[server][0]
        dt = step * max(1.0, len(active) / cores)
        busy = workers - len(available)
        parked = min(len(available), issue - job)
        wait_head = "call" not in active and take < n
        counts = dict(window=issue - take, queued=issue - job - parked, ready=len(ready),
                      bytes=held, workers=busy, input=sent - received)
        for key, value in counts.items():
            peaks[key] = max(peaks[key], value)
            totals[key] += value * dt
        totals["slot"] += dt * (scan_free and slot_full)
        totals["byte"] += dt * (scan_free and not slot_full and byte_full)
        totals["input_wait"] += dt * (scan_free and not slot_full and not byte_full
                                      and blocks[issue].chunk > received)
        totals["head"] += dt * wait_head
        totals["hol"] += dt * (wait_head and bool(ready))
        totals["idle"] += dt * (len(available) - parked)
        totals["parked"] += dt * parked
        totals["runnable"] += (dt - step) * len(active)
        totals["worker_runnable"] += (dt - step) * busy
        totals["cpu"] += step * len(active)
        for task in active.values():
            task[0] -= step
        now += dt
        _, i, begin, prev, cpu = active.pop(server)
        role = "work" if isinstance(server, int) else server
        parent = len(path)
        path.append((prev, role, i, now - begin, cpu))
        if role == "scan":
            marks[i]["issue"] = now
            issue += 1
        elif role == "work":
            ready.add(i)
            held += blocks[i].size
            peaks["bytes"] = max(peaks["bytes"], held)
            peaks["ready"] = max(peaks["ready"], len(ready))
            marks[i]["ready"] = now
            available.append(server)
        elif role == "call":
            marks[i]["end"] = now
            finished += 1
        else:
            sent += 1

    critical = Counter()
    chain = []
    while parent != -1:
        parent, role, i, elapsed, cpu = path[parent]
        critical[role] += cpu
        critical["runnable"] += elapsed - cpu
        if detail:
            chain.append((role, i, elapsed, cpu))
    assert abs(sum(critical.values()) - now) < 1e-6
    result = dict(wall=now + fixed, gate=gate, path=dict(critical), peak=dict(peaks),
                  integral=dict(totals))
    if detail:
        result.update(events=marks, chain=chain[::-1])
    return result
