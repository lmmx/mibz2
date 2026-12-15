"""Replay actual certificates with an explicit FIFO and direct account entries. Local alternatives."""

from collections import Counter
from statistics import median
from bisect import bisect_right
from heapq import heapreplace
from pathlib import Path
import sys


def panels(f):
    while h := f.readline():
        a, b, n, target, delay, used = h.split()
        yield (
            a,
            b,
            int(target),
            int(delay),
            int(used),
            [tuple(map(int, f.readline().split())) for _ in range(int(n))],
        )


def run(jobs, control, witness=None):
    s = read = 0
    ends = []
    takes = []
    issues = []
    counts = Counter()
    depth = Counter()
    free = [0] * 8
    inline = False
    for i, (a, w, r, large) in enumerate(jobs):
        choose = control == "proof" and i in witness
        acted = False
        # Last small job may have been executed at the scanner.
        if control in ("always", "if_blocked") and i and not jobs[i - 1][3]:
            inline = False
            if control == "always":
                inline = True
        else:
            inline = False
        start = s
        while True:
            j = bisect_right(takes, s)
            debt = [h for h in range(j, i) if jobs[h][3] or ends[h] > s]
            assert i - j <= 16 and len(debt) <= 8
            ok = i - j < 16 and len(debt) < 8
            if start == s and (
                inline
                or (control == "if_blocked" and not ok and i and not jobs[i - 1][3])
            ):
                counts["inline"] += 1
                counts["work"] += jobs[i - 1][1]
                counts["immediate"] += ok
                assert ends[i - 1] > s
                s = ends[i - 1]
                inline = False
                continue
            if ok:
                break
            h = takes[j]
            options = (
                sorted((ends[z], z) for z in debt if not jobs[z][3] and ends[z] < h)
                if i - j < 16
                else []
            )
            if options and (control == "full" or choose):
                jump = options[0][0] if control == "full" else witness[i]
                emit = [z for t, z in options if t == jump]
                assert emit and not acted
                z = max(emit)
                depth[i - z] += 1
                counts["signals"] += 1
                counts["tied"] += len(emit) > 1
                s = jump
                acted = True
            else:
                s = h
        if control == "proof":
            assert choose == acted
        s += a
        issues.append(s)
        # The assignment is equivalent for small jobs that stay on
        # the scanner. In either execution a worker is always available.
        end = max(s, free[0]) + w
        assert end == s + w
        heapreplace(free, end)
        ends.append(end)
        t = max(read, end)
        takes.append(t)
        read = t + r
    return takes, issues, counts, depth


def main():
    metrics = {}
    with open(sys.argv[2]) as c:
        h = c.readline().split()
        for row in c:
            r = dict(zip(h, row.split(), strict=True))
            k = (r["cell"], r["round"], r["objective"], r["first_only"])
            metrics[k] = int(r["min"])
    print(
        "cell round original immediate older max_age final_min all_take_min refined older_final blocked_inline us_inline delay_ns all_ns take_ns"
    )
    vals = {}
    with open(sys.argv[1]) as f, open(sys.argv[3]) as w:
        for a, b, target, delay, used, jobs in panels(f):
            f0, q, c, v = run(jobs, "full")
            assert f0[-1] == target and c["signals"] == used
            assert run(jobs, "none")[0][-1] == delay
            by = {}
            for m, z in (("2", "0"), ("1", "0"), ("0", "0"), ("0", "1")):
                x, y, u, t, n, *vals1 = w.readline().split()
                assert (a, b, m, z) == (x, y, u, t)
                ticket = dict(
                    zip(map(int, vals1[::2]), map(int, vals1[1::2]), strict=True)
                )
                assert len(vals1) == 2 * len(ticket) and len(ticket) == metrics[
                    a, b, m, z
                ] == int(n)
                takes, issues, price, d = run(jobs, "proof", ticket)
                assert (
                    takes[-1] == target and min(t - s for t, s in zip(takes, f0)) >= 0
                )
                assert min(t - s for t, s in zip(issues, q)) >= 0
                if m != "0":
                    assert takes == f0
                if m == "2":
                    assert issues == q and len(ticket) == used
                assert price["signals"] == int(n)
                by[m, z] = (int(n), int(n) - d[1])
            l, _, work, _ = run(jobs, "if_blocked")
            h, _, other, _ = run(jobs, "always")
            assert target <= l[-1] and target <= h[-1]
            u, other1 = by["0", "0"]
            numbers = (
                used,
                v[1],
                used - v[1],
                max(v),
                u,
                by["1", "0"][0],
                by["0", "1"][0],
                other1,
                work["inline"],
                work["work"] / 1000,
                l[-1] - target,
                h[-1] - target,
                delay - target,
            )
            print(a, b, *numbers)
            vals.setdefault(a, []).append(numbers)
        assert not w.readline()
    for a, s in vals.items():
        print(a, "median", *(median(v) for v in zip(*s)))


if __name__ == "__main__":
    main()
