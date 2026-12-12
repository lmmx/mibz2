"""Explicit allocation, residual dates and independent certificate replay."""

from bisect import bisect_left, bisect_right
from statistics import median
from observe_check import panels, run
from heapq import heapreplace
from collections import Counter
import sys


def verify(jobs, option, signal=None, k=1, add=0):
    issues = []
    finishes = []
    takes = []
    free = [0] * 8
    now = read = 0
    sizes = Counter()
    for i, (scan, d, r, big) in enumerate(jobs):
        # independent start test, inspecting all active indices.
        def resources(t):
            first = bisect_right(takes, t)
            debt = sum((jobs[j][3] or finishes[j] > t) for j in range(first, i))
            assert debt <= 8 and i - first <= 16
            return debt == 8, i - first == 16

        blocked, full = resources(now)
        if blocked or full:
            later = takes[bisect_right(takes, now) :] + [
                v
                for j, v in enumerate(finishes[-16:], max(i - 16, 0))
                if v > now and not jobs[j][3]
            ]
            when = next(t for t in sorted(later) if not any(resources(t)))
        else:
            when = now

        def can_inline():
            if option == "local":
                return True
            if option == "permit":
                return blocked
            if option == "proof":
                return signal.get(i, 0) < 0
            return False

        own = when > now and not jobs[i - 1][3] and can_inline()
        if own:
            # No preemption in the local action. The completion has already
            # been booked at the right date, whether or not we observe a take.
            assert finishes[-1] == now + (jobs[i - 1][1] * k + add)
            now = finishes[-1]
            sizes["local"] += 1
            sizes["work"] += jobs[i - 1][1]
            if when < now:
                sizes["lag"] += now - when
                sizes["races"] += 1
                if when in takes:
                    sizes["take"] += 1
                else:
                    sizes["small"] += 1
        if option == "proof" and i in signal:
            v = signal[i]
            if v > 0:
                assert not own and when > now and when <= v
                assert any(
                    finishes[j] == v and not jobs[j][3]
                    for j in range(max(0, i - 16), i)
                )
                assert takes[bisect_left(takes, when)] > v
                sizes["paid"] += 1
                now = v
            else:
                assert own
        while any(resources(now)):
            now = takes[bisect_right(takes, now)]
        if signal is not None and i in signal:
            assert abs(signal[i]) == now
        assert now >= when
        if option in ("local", "permit"):
            if not own:
                assert now == when
            else:
                assert now == max(when, finishes[-1])
        now += scan
        assert free[0] <= now
        issues.append(now)
        # Check if local at issue, which determines placement of this job.
        first = bisect_right(takes, now)
        # Immediately after charging the new issue, excluding its nonzero service.
        need = sum(jobs[j][3] or finishes[j] > now for j in range(first, i)) == 7
        short = not big and i + 1 < len(jobs)
        inline = (
            short
            and (need or i - first == 15)
            and (
                (option == "proof" and signal.get(i + 1, 0) < 0)
                or option == "local"
                or (option == "permit" and need)
            )
        )
        end = now + (k * d + add if inline else d)
        if not inline:
            heapreplace(free, end)
        else:
            sizes["placed"] += 1
        finishes.append(end)
        t = max(read, end)
        takes.append(t)
        read = t + r
    assert sizes["placed"] == sizes["local"]
    return takes, issues, sizes


def safety(jobs):
    gaps = []
    last = 0
    for i, j in enumerate(jobs):
        s, d, _, b = j
        if b:
            continue
        if i + 1 < len(jobs):
            tot = 0
            for h in range(i + 1, len(jobs)):
                tot += jobs[h][0]
                if jobs[h][3]:
                    gaps.append(tot - d)
                    last = max(last, h - i)
                    break
    return min(gaps), last


def main():
    vals = {}
    print(
        "cell round gap max foreign_issue own_issue foreign_take own_take foreign_end own_end races take older bound local permit plus1 plus2 plus4 rate2 rate4"
    )
    with open(sys.argv[1]) as f, open(sys.argv[2]) as w, open(sys.argv[3]) as g:
        header = g.readline().split()
        for a, b, target, delay, used, jobs in panels(f):
            t0, u0, _, _ = run(jobs, "full")
            verified = []
            for m in ("2", "1", "0"):
                metric = dict(zip(header, g.readline().split(), strict=True))
                x, y, z, one, out, home, *vals1 = w.readline().split()
                assert (
                    (a, b, m) == (x, y, z)
                    and one == "1"
                    and metric["foreign"] == out
                    and metric["own"] == home
                )
                ticket = dict(
                    zip(map(int, vals1[::2]), map(int, vals1[1::2]), strict=True)
                )
                assert len(vals1) == len(ticket) * 2 == 2 * (int(out) + int(home))
                t, u, c = verify(jobs, "proof", ticket)
                assert c["paid"] == int(out) and c["local"] == int(home)
                assert t[-1] == t0[-1] == target
                assert all(i <= j for i, j in zip(t0, t)) and all(
                    i <= j for i, j in zip(u0, u)
                )
                if m != "0":
                    assert t == t0
                if m == "2":
                    assert u == u0
                verified.extend([int(out), int(home)])
            gap, depth = safety(jobs)
            t, u, c = verify(jobs, "local")
            earlier = run(jobs, "if_blocked")
            assert t == earlier[0] and u == earlier[1]
            assert gap > 0 and depth <= 2
            assert 0 <= t[-1] - target <= c["lag"]
            sensitivity = [verify(jobs, "permit")[0][-1] - target]
            for k, add in ((1, 1000), (1, 2000), (1, 4000), (2, 0), (4, 0)):
                a1, _, _ = verify(jobs, "local", k=k, add=add)
                sensitivity.append(a1[-1] - target)
            numbers = (
                gap,
                depth,
                *verified,
                c["races"],
                c["take"],
                c["small"],
                c["lag"],
                t[-1] - target,
                *sensitivity,
            )
            print(a, b, *numbers)
            vals.setdefault(a, []).append(numbers)
        assert not w.readline() and not g.readline()
    for a, s in vals.items():
        print(a, "median", *(median(v) for v in zip(*s)))


if __name__ == "__main__":
    main()
