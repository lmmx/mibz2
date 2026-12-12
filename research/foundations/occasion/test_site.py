"""Independent finite search over schedules. Compare every optimum with both C++ runs."""

from observe_check import run
import random, sys, subprocess, tempfile, pathlib


def search(jobs):
    baseline, u, _, _ = run(jobs, "full")
    delay = run(jobs, "none")[0][-1]
    # No truncation or merging while checking these small instances.
    best = {}
    leaves = states = 0

    def rec(i, prev, takes, ends, perm, all_t, all_u, early, paid, local):
        nonlocal leaves, states
        states += 1
        if i == len(jobs):
            leaves += 1
            assert takes[-1] >= baseline[-1]
            if takes[-1] != baseline[-1]:
                return
            for m, cond in enumerate([True, all_t, all_u]):
                if cond:
                    for key in (
                        [(m, 1, 0)]
                        + ([(m, 0, 0)] if not local else [])
                        + ([(m, 0, 1)] if not local and early and m == 0 else [])
                    ):
                        best[key] = min(
                            best.get(key, (len(jobs) + 1, 0)), (paid, local)
                        )
            return

        def eligible(t):
            return sum(a > t for a in takes) < 16 and sum(a > t for a in perm) < 8

        available = eligible(prev)
        calendar = {prev} | {a for a in takes + perm if a > prev}
        starts = sorted(t for t in calendar if eligible(t))
        first = starts[0]
        default = prev if available else min(t for t in takes if t >= first)
        choices = [(default, 0, 0)]
        if not available:
            choices.extend((t, 1, 0) for t in starts if t < default)
            if not jobs[i - 1][3]:
                choices.append((next(t for t in starts if t >= ends[-1]), 0, 1))
        s, w, r, b = jobs[i]
        for t, c, h in choices:
            x = t + s
            y = x + w
            z = max(y, (takes[-1] + jobs[i - 1][2] if i else 0))
            assert z >= baseline[i] and x >= u[i]
            rec(
                i + 1,
                x,
                takes + [z],
                ends + [y],
                perm + [z if b else y],
                all_t and z == baseline[i],
                all_u and x == u[i],
                early and (not c or t == first),
                paid + c,
                local + h,
            )

    rec(0, 0, [], [], [], True, True, True, 0, 0)
    return baseline[-1], delay, best, leaves, states


def test(plain, site):
    gen = random.Random(161)
    panels = []
    for r in (16, 18):
        jobs = (
            [(1, 1, r, 0), (1, 1, 1, 0)]
            + [(1, 100, 1, 1)] * 7
            + [(1, 9, 1, 0), (1, 1000, 1, 1)]
        )
        panels.append(jobs)
        print("example", r, run(jobs, "full")[0][-1], run(jobs, "none")[0][-1])
    for i in range(1200):
        jobs = []
        for j in range(gen.randint(12, 23)):
            b = gen.choice((0, 1, 1))
            jobs.append(
                (
                    gen.randint(1, 2),
                    gen.randint(12, 27) if b else gen.randint(2, 14),
                    gen.randint(1, 3),
                    b,
                )
            )
        panels.append(jobs)
    inputs = []
    table = {}
    total = visited = max_leaf = 0
    for i, jobs in enumerate(panels):
        x, d, b, h, w = search(jobs)
        total += h
        visited += w
        max_leaf = max(max_leaf, h)
        table[i] = b
        inputs += [f"T {i} {len(jobs)} {x} {d} {b[(2, 0, 0)][0]}"] + [
            " ".join(map(str, z)) for z in jobs
        ]
    text = "\n".join(inputs) + "\n"
    tested = 0
    with tempfile.TemporaryDirectory() as d:
        for active, exe in enumerate([plain, site]):
            f = pathlib.Path(d) / "schedule"
            res = subprocess.run(
                [exe, str(f)], input=text, text=True, capture_output=True, check=True
            )
            for row in res.stdout.splitlines()[1:]:
                cell, k, m, choice, _, paid, own, *_ = row.split()
                expected = table[int(k)][int(m), active, 0 if active else int(choice)]
                assert (int(paid), int(own) if active else 0) == expected
                tested += 1
    assert tested == 7 * len(panels)
    print(
        "cases",
        len(panels),
        "schedules",
        total,
        "max",
        max_leaf,
        "states",
        visited,
        "comparisons",
        tested,
    )


if __name__ == "__main__":
    test(*sys.argv[1:])
