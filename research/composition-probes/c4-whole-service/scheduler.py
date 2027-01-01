"""Single-epoch C4 event replay at fixed task service. No same-cost claim across machines."""

from collections import deque
from dataclasses import dataclass
from heapq import heappop, heappush
from itertools import count
from math import isclose


@dataclass(slots=True, frozen=True)
class Task:
    pre: float  # start to exact-length attempt, or the whole nonrank plan
    follow: float  # rank chase, once, regardless of claim success
    write: float  # final spelling, CRC and destination ownership
    rank: bool


@dataclass(slots=True, frozen=True)
class Result:
    wall: float
    work: float
    idle: float
    window_idle: float
    end_idle: float
    direct: int
    peak: int
    last: int


def run(tasks, w, span=4):
    # One busy worker owns each event. Equal-time events run in insertion order.
    # Finish work takes priority over plans. A failed direct claim cannot drain
    # the frontier until the same worker has finished the chase and submitted.
    n = len(tasks)
    assert n and w >= 1 and span >= 1
    q = []
    stamp = count()
    pending = set()
    ready = deque()

    def start(delay, kind, i):
        assert delay >= 0
        heappush(q, (t + delay, next(stamp), kind, i))

    front = next_job = direct = peak = ended = 0
    window = end = t = 0
    while True:
        while len(q) < w:
            if ready:
                i = ready.popleft()
                start(tasks[i].write, "done", i)
            elif next_job < n and next_job - front < w * span:
                i = next_job
                next_job += 1
                peak = max(peak, next_job - front)
                x = tasks[i]
                start(x.pre, "claim" if x.rank else "submit", i)
            else:
                break
        if not q:
            break
        dt = (q[0][0] - t) * (w - len(q))
        if next_job == n:
            end += dt
        else:
            window += dt
        t, _, which, i = heappop(q)
        x = tasks[i]
        if which == "claim":
            assert i >= front
            if i == front:
                direct += 1
                front += 1
                start(x.follow + x.write, "done", i)
            else:
                start(x.follow, "submit", i)
        elif which == "submit":
            assert i >= front and i not in pending
            pending.add(i)
        else:
            assert which == "done" and i < front
            ended += 1
            last = i
        while front in pending:
            pending.remove(front)
            ready.append(front)
            front += 1
    work = sum(x.pre + x.follow + x.write for x in tasks)
    assert n == front == next_job == ended and not pending and not ready
    assert isclose(t * w, work + end + window, rel_tol=1e-9, abs_tol=1e-8)
    return Result(t, work, (end + window) / w, window / w, end / w, direct, peak, last)


def observed(blocks, w, extract=None):
    tasks = []
    for b in blocks:
        rank = bool(b["rank_path"])
        a, bwt, c = b["claim"], b["chase"], b["total"] - b["claim"] - b["chase"]
        if extract:
            cut = extract(b)
            if rank:
                bwt -= cut
            else:
                a -= cut
        tasks.append(Task(a, bwt, c, rank))
    return run(tasks, w)


def tests():
    a = Task(1, 2, 3, True)
    b = Task(2, 0, 4, False)
    assert run([a, b, a, b], 1).wall == 24
    # Release at the claim. The much longer first write overlaps a second direct one.
    x = run([Task(2, 1, 20, True), Task(3, 2, 1, True)], 2)
    assert x.wall == 23 and x.direct == 2 and x.last == 0 and x.idle == 8.5
    # Out of order, chased before submission, finish is handed back to another worker.
    x = run([Task(8, 0, 1, True), Task(1, 1, 5, True)], 2)
    assert x.wall == 13 and x.direct == 1 and x.last == 1
    # Earlier length arrives mid-chase. Submission and write still wait for it.
    x = run([Task(5, 0, 1, True), Task(1, 6, 5, True)], 2)
    assert x.wall == 12 and x.direct == 1 and x.last == 1
    # One long head fills the finite window and stalls the other worker.
    x = run([Task(50, 0, 1, False)] + [a] * 9, 2)
    assert x.window_idle == 14.5 and x.peak == 8
    print("FIFO and length-order replay tests passed")


if __name__ == "__main__":
    tests()
