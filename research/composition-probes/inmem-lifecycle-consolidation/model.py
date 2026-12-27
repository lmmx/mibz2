"""Every interleaving of small `par_fused` pools: `model.py` checks the wakeup and barrier rules
of src/pooled/par_fused.rs, and that four broken variants of them are caught.

One step is one critical section. A `notify` is a step of its own after the unlock, a condition
variable may wake a sleeper for no reason, and `notify_one` may pick any sleeper. The reader may
stop taking blocks for ever, or be dropped, between any two of its steps.

Checked in every reachable state:
- `counted`: with `state` unlocked and no halt, no worker is parked without a permit while more
  candidates are claimable than permits are out;
- `idle`: if only a spurious wakeup could move a worker, no worker sleeps while work is claimable;
- `tail`: after a delivery that leaves nothing to claim, no worker is parked without a permit;
- `ends`: some thread can always move until every thread has finished.
"""
import sys
from collections import namedtuple

# pc of a worker: R ready to claim, D decoding candidate j, S asleep, A awake and re-locking, X gone
# pc of the caller: T take, C claim, D decoding j, W check then wait, S asleep, A awake, N notifying,
# H halt (drop), X gone
S = namedtuple("S", "base next done ready parked permits work_notes front_note wait stop caller workers")


def run(sizes, chain, workers, window, floor, cap, variant="shipped"):
    """`sizes[i]`: candidate i's bytes; `chain`: the candidates on the block chain, in order."""
    n = len(sizes)

    def claimable(s):
        limit = window if s.ready < cap else floor
        return min(max(limit - (s.next - s.base), 0), max(n - s.next, 0))

    def put(ws, i, w):
        return ws[:i] + (w,) + ws[i + 1:]

    def publish(s, j):
        if j < s.base:
            return s
        s = s._replace(done=s.done | {j}, ready=s.ready + sizes[j])
        return s._replace(front_note=True) if s.wait == j else s

    def steps(s):
        k, pc, arg = s.caller
        goal = chain[k] if k < len(chain) else None
        # the caller
        if pc == "T":
            yield s._replace(caller=(k, "H", None))
            if goal is not None:
                skipped = {j for j in s.done if j < goal}
                t = s._replace(done=s.done - skipped, ready=s.ready - sum(sizes[j] for j in skipped),
                               base=max(s.base, goal))
                took = goal in t.done
                if took:
                    t = t._replace(done=t.done - {goal}, ready=t.ready - sizes[goal], base=goal + 1)
                t = t._replace(next=max(t.next, t.base))
                if variant == "one-per-take":
                    m = min(1, t.parked) if took or skipped else 0
                elif variant == "none-on-skip":
                    m = min(max(claimable(t) - t.permits, 0), t.parked) if took else 0
                elif t.next >= n:
                    m = t.parked  # nothing left to claim: let them finish
                else:
                    m = min(max(claimable(t) - t.permits, 0), t.parked)
                t = t._replace(parked=t.parked - m, permits=t.permits + m)
                after = (k + 1, "T", None) if took else (k, "C", None)
                yield t._replace(caller=(k, "N", (m, after)) if m else after)
        elif pc == "N":
            m, after = arg
            yield s._replace(work_notes=s.work_notes + 1, caller=(k, "N", (m - 1, after)) if m > 1 else after)
        elif pc == "C":
            if claimable(s):
                yield s._replace(next=s.next + 1, caller=(k, "D", s.next))
            else:
                yield s._replace(caller=(k, "W", None))
        elif pc == "D":
            yield publish(s, arg)._replace(caller=(k, "T", None))
        elif pc in "WA":
            if goal in s.done or s.stop:
                yield s._replace(wait=None, caller=(k, "T", None))
            else:
                yield s._replace(wait=goal, caller=(k, "S", None))
        elif pc == "S":
            if s.front_note:
                yield s._replace(front_note=False, caller=(k, "A", None))
        elif pc == "H":
            # (halt sets `stop`, then notifies all while it holds `state`)
            ws = tuple(("A", None) if w[0] == "S" else w for w in s.workers)
            if variant == "silent-halt":
                ws = s.workers
            yield s._replace(stop=True, workers=ws, caller=(k, "X", None))
        # a front notification with nobody asleep is lost
        if s.front_note and pc != "S":
            yield s._replace(front_note=False)
        asleep = [i for i, w in enumerate(s.workers) if w[0] == "S"]
        if s.work_notes:
            for i in asleep:
                yield s._replace(work_notes=s.work_notes - 1, workers=put(s.workers, i, ("A", None)))
            if not asleep:
                yield s._replace(work_notes=s.work_notes - 1)
        for i, (wpc, j) in enumerate(s.workers):
            if wpc == "R" or (wpc == "A" and s.permits):
                t = s._replace(permits=s.permits - 1) if wpc == "A" else s
                if t.stop or t.next >= n:
                    yield t._replace(workers=put(t.workers, i, ("X", None)))
                elif claimable(t):
                    yield t._replace(next=t.next + 1, workers=put(t.workers, i, ("D", t.next)))
                else:
                    yield t._replace(parked=t.parked + 1,
                                     workers=put(t.workers, i, ("A" if t.permits else "S", None)))
            elif wpc == "A":
                yield s._replace(workers=put(s.workers, i, ("X" if s.stop else "S", None)))
            elif wpc == "D":
                yield publish(s, j)._replace(workers=put(s.workers, i, ("R", None)))

    def spurious(s):
        for i, w in enumerate(s.workers):
            if w[0] == "S":
                yield s._replace(workers=put(s.workers, i, ("A", None)))
        if s.caller[1] == "S":
            yield s._replace(caller=(s.caller[0], "A", None))

    start = S(0, 0, frozenset(), 0, 0, 0, 0, False, None, False, (0, "T", None), (("R", None),) * workers)
    seen, todo = {start}, [start]
    while todo:
        s = todo.pop()
        real = list(steps(s))
        over = s.caller[1] == "X" and all(w[0] == "X" for w in s.workers)
        if not real and not over:
            return len(seen), f"ends: {s}"
        if not s.stop:
            if s.parked and s.permits < claimable(s):
                return len(seen), f"counted: {s}"
            if variant == "shipped" and s.caller[1] == "T" and s.caller[0] and s.next >= n and s.base == n and s.parked:
                return len(seen), f"tail: {s}"
            moving = s.work_notes or any(w[0] in "RDA" for w in s.workers)
            if not moving and s.caller[1] != "N" and claimable(s) and any(w[0] == "S" for w in s.workers):
                return len(seen), f"idle: {s}"
        for t in (*real, *spurious(s)):
            if t not in seen:
                seen.add(t)
                todo.append(t)
    return len(seen), None


def barrier(stripes, workers, variant="shipped"):
    """The scan: each thread brings in its stripe or fails (refusal, or a panic), the last stripe
    in publishes, and a failed spawn or a drop may halt it at any time."""
    # thread pc: G scanning, P publishing, H halting, L about to look, S asleep, X gone
    start = (stripes, False, False, ("G",) * (workers + 1))
    seen, todo = {start}, [start]
    while todo:
        missing, over, stop, ts = todo.pop()
        out = []
        for i, t in enumerate(ts):
            def go(pc, missing=missing, over=over, stop=stop, wake=False):
                us = tuple("L" if wake and u == "S" else u for u in ts)
                out.append((missing, over, stop, us[:i] + (pc,) + us[i + 1:]))
            if t == "G":
                if i < stripes:
                    go("P" if missing == 1 else "L", missing=missing - 1)
                    go("X" if variant == "panic-unseen" else "H")
                else:
                    go("L")
                if i == 0:
                    go("H")
            elif t == "P":
                go("L", over=True, wake=True)
                go("H")
            elif t == "H":
                go("L", over=True, stop=True, wake=True)
            elif t == "L":
                go("X" if over else "S")
        if not out and any(t != "X" for t in ts):
            return len(seen), f"ends: {(missing, over, stop, ts)}"
        for t in out:
            if t not in seen:
                seen.add(t)
                todo.append(t)
    return len(seen), None


# (sizes, chain, workers, window, floor, cap). Sizes against the cap: 0 a false magic or a small
# block, 1 an ordinary block, 3 one that closes the cap alone.
CASES = {
    "window": ((1,) * 6, range(6), 3, 3, 2, 99),
    "cap": ((3, 0, 0, 0, 0, 0), range(6), 3, 5, 1, 3),
    "cap, mixed": ((1, 3, 1, 0, 3, 1), range(6), 2, 4, 2, 3),
    "false magics": ((1, 0, 0, 0, 1, 1, 1), (0, 4, 5, 6), 3, 3, 2, 99),
    "false magics that decode": ((1, 1, 1, 1, 1, 1), (0, 3, 5), 2, 3, 2, 2),
    "one block": ((1,), range(1), 3, 4, 2, 99),
    "no worker": ((1, 3, 1), range(3), 0, 4, 2, 3),
}
BROKEN = {
    "one-per-take": "one wakeup for each delivery, however many candidates it opens",
    "none-on-skip": "no wakeup when only skipped false magics open the window",
    "silent-halt": "a halt that wakes nobody",
}


def main():
    bad = False
    for name, (sizes, chain, *rest) in CASES.items():
        states, fault = run(sizes, tuple(chain), *rest)
        bad |= fault is not None
        print(f"shipped       {name:<26}{states:>9} states  {fault or 'ok'}")
    for variant, what in BROKEN.items():
        faults = {}
        for name, (sizes, chain, *rest) in CASES.items():
            fault = run(sizes, tuple(chain), *rest, variant=variant)[1]
            if fault:
                faults[name] = fault.split(":")[0]
        bad |= not faults
        print(f"{variant:<14}{what}: caught by {faults or 'NOTHING'}")
    for stripes, workers in ((1, 0), (1, 3), (3, 2), (4, 3), (2, 4)):
        states, fault = barrier(stripes, workers)
        bad |= fault is not None
        print(f"barrier       {stripes} stripes, {workers} workers{states:>14} states  {fault or 'ok'}")
    fault = barrier(4, 3, "panic-unseen")[1]
    bad |= fault is None
    print(f"panic-unseen  a scan that panics without counting its stripe in: caught by {fault}")
    return bad


if __name__ == "__main__":
    sys.exit(main())
