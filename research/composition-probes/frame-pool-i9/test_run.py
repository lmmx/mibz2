#!/usr/bin/env python3
"""The runner end to end with a stand-in `perf`, for a machine without the counters.

  test_run.py BINS.json FILES.json

FILES.json has the nine real inputs, or without x4 and x1 where there is no corpus: runs.bz2 then takes
their cells, and is named as doing so. The stand-in insists on `-a --delay=-1 --control fifo:CTL,ACK`
and reports, as each event's value, how many times the probe enabled it. So this shows that a closed or
invalid gate leaves nothing timed, that an open one leads to every registered cell and arm, each by its
own build, that each counted call is bracketed once, that every output is the registered one, and that
the scorer refuses the short run for being short. Then the whole registered schedule runs with the
processes themselves replaced (`schedule`). It reads no time.
"""

import contextlib
import hashlib
import io
import itertools
import json
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import fp_run
import plan
import score
import test_score

PERF = r"""#!/usr/bin/env python3
import os, subprocess, sys, threading
a = sys.argv[1:]
ctl, events, cmd = None, "", a[a.index("--") + 1:]
for i, x in enumerate(a[:a.index("--")]):
    if x == "--control": ctl = a[i + 1][5:].split(",")
    if x == "-e": events = a[i + 1]
if ctl and not {"-a", "--delay=-1"} <= set(a[:a.index("--")]):
    sys.exit("not machine-wide, or counting before it is told to")
on = [0]
def serve():
    with open(ctl[0]) as c, open(ctl[1], "w") as k:
        for line in c:
            on[0] += line.strip() == "enable"
            k.write("ack\n"); k.flush()
if ctl:
    t = threading.Thread(target=serve); t.start()
r = subprocess.run(cmd)
if ctl: t.join()
for n in events.split(","):
    print(f"{on[0] if ctl else 1},{os.environ.get('TEST_IMC_UNIT', 'MiB')},{n},1000000,100.00,,", file=sys.stderr)
sys.exit(r.returncode)
"""


def schedule():
    """The registered run, not the smoke one, with every process replaced: what is started, in what
    order and how often, and that the gate's own answer decides what follows."""

    def go(**how):
        want = {
            tuple(r[k] for k in ("phase", "layout", "arm", "file", "round")): r
            for r in test_score.synth(**how)
            if "arm" in r
        }
        log, bins = [], {f"{x}/{a}": f"sha-{x}-{a}" for x in plan.LAYOUTS for a in plan.ARMS}
        gate, visit = iter(range(10**6)), iter(plan.visits())

        def answer(cmd, counted=False):
            exe, file, threads, *flags = cmd
            log.append(("counted" if counted else "route" if flags else "decode", exe, file))
            assert threads == str(plan.THREADS) and flags in ([], ["--route"])
            _, layout, arm = exe.split("-", 2)
            if counted:
                key = ("gate", layout, arm, file, next(gate) // 3)
            elif flags:
                key = ("route", layout, arm, file, 0)
            else:
                before = sum(1 for x in log if x == log[-1])
                phase = ("check", "warm")[before - 1] if before < 3 else "time"
                key = (phase, layout, arm, file, next(visit)[0] if phase == "time" else 0)
            keep = ("phase", "layout", "arm", "file", "round", "exe_sha256")
            return {k: v for k, v in want[key].items() if k not in keep}

        fakes = dict(
            digest=lambda exe: exe,
            spin=lambda exe: log.append(("spin", exe)),
            settle=lambda s: log.append(("pause", s)),
            decode=lambda cmd: (answer(cmd), ""),
            counted=lambda cmd: answer(cmd, True),
            machine=lambda: {"thp": "always [madvise] never", "anon_huge_kb": 0},
        )
        real = {k: getattr(fp_run, k) for k in fakes}
        with tempfile.TemporaryDirectory() as td, contextlib.redirect_stdout(io.StringIO()):
            try:
                vars(fp_run).update(fakes)
                fp_run.run(os.path.join(td, "o"), bins, {f: f for f in plan.FILES}, False)
            finally:
                vars(fp_run).update(real)
            with open(os.path.join(td, "o")) as f:
                return log, [json.loads(x) for x in f]

    for how, verdict in (
        (dict(f=0.975), "FRAMES"),
        (dict(reads=(-60, 0), timed=False), "STOP_AT_GATE"),
    ):
        log, rows = go(**how)
        assert score.score(rows)["verdict"] == verdict, score.score(rows).get("reasons")
        # every process has its pause (two seconds if it is counted) and its spin just before it
        assert len(log) % 3 == 0
        for (a, s), (b, by), call in zip(log[::3], log[1::3], log[2::3], strict=True):
            assert (a, b, by) == ("pause", "spin", call[1]), call
            assert s == (2.0 if call[0] == "counted" else 0.0), call
        # and it is the build its record names
        assert [r["exe_sha256"] for r in rows if "arm" in r] == [c[1] for c in log[2::3]]
        assert all(r["exe_sha256"] == f"sha-{r['layout']}-{r['arm']}" for r in rows if "arm" in r)
        counted = [i for i, c in enumerate(log[2::3]) if c[0] == "counted"]
        assert len(counted) == 36 and counted == list(range(counted[0], counted[0] + 36))
        done = [
            tuple(r[k] for k in ("round", "file", "layout", "arm"))
            for r in rows
            if r["phase"] == "gate"
        ]
        assert done == [
            (r, "x4", "default", a) for r in range(12) for a in plan.order(plan.ARMS, r)
        ]
        done = [
            tuple(r[k] for k in ("round", "file", "layout", "arm"))
            for r in rows
            if r["phase"] == "time"
        ]
        assert done == (list(plan.visits()) if verdict == "FRAMES" else [])
        if verdict == "STOP_AT_GATE":
            assert counted[-1] == len(log) // 3 - 1, "something ran behind a closed gate"
    # a decode that dies is recorded as failed, whatever it had printed
    died = fp_run.decode([sys.executable, "-c", "print('{}'); raise SystemExit('no')"])[0]
    assert (died["failed"], died["exit"]) == ("no", 1)
    assert plan.PRESPIN_MS == 100 and plan.THREADS == 10

    assert {tuple(plan.order(plan.ARMS, i)) for i in range(6)} == set(
        itertools.permutations(plan.ARMS)
    )
    x4 = [i for i, v in enumerate(plan.visits()) if v[1] == "x4"]
    for f, (_, _, n) in plan.FILES.items():
        mine = [(i, x) for i, (_, g, x, _) in enumerate(plan.visits()) if g == f]
        first = [x for _, x in mine[::6]]
        assert abs(first.count("default") - first.count("jcc32")) <= 6, (f, "one layout goes first")
        # the same number of x4 rounds between one visit and the next, give or take one
        gaps = {sum(a[0] < i < b[0] for i in x4) // 6 for a, b in itertools.pairwise(mine[::6])}
        assert f == "x4" or gaps <= {plan.ROUNDS // n, plan.ROUNDS // n + 1}, (f, gaps)


def sha256(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def main():
    schedule()
    bins, files = sys.argv[1:3]
    with open(bins) as f:
        build = {k: sha256(p) for k, p in json.load(f).items()}
    with open(files) as f:
        real = json.load(f)
    absent = [f for f in ("x4", "x1") if f not in real]
    with tempfile.TemporaryDirectory() as td:
        with open(os.path.join(td, "perf"), "w") as f:
            f.write(PERF)
        os.chmod(f.name, 0o755)
        env = dict(os.environ, PATH=td + os.pathsep + os.environ["PATH"])
        run = [sys.executable, "-B", "-I", os.path.join(HERE, "fp_run.py")]

        def machine(**more):
            r = subprocess.run(
                [*run, "machine"], env=env | more, check=True, capture_output=True, text=True
            )
            return json.loads(r.stdout)["imc"]

        assert machine() is True and machine(TEST_IMC_UNIT="") is False

        def go(name, gate, files=None):
            files = files or stood_in
            out = os.path.join(td, name)
            r = subprocess.run(
                [*run, "run", "--out", out, "--bins", bins, "--files", files, "--smoke"],
                env=env | {"FP_SMOKE_GATE": gate},
                capture_output=True,
                text=True,
            )
            if not os.path.exists(out):
                return r, None
            assert r.returncode == 0, r.stderr[-2000:]
            with open(out) as f:
                return r, [json.loads(x) for x in f]

        # what stands in for a file has that file's output: the records are held to it below
        output = {f: plan.FILES["runs" if f in absent else f][:2] for f in plan.FILES}
        if absent:
            files = os.path.join(td, "files.json")
            with open(files, "w") as f:
                json.dump(real | {k: real["runs"] for k in absent}, f)

        stood_in = files

        # a missing input stops it before anything is measured
        with open(files) as f:
            some = {k: v for k, v in json.load(f).items() if k != "h06"}
        with open(os.path.join(td, "some.json"), "w") as f:
            json.dump(some, f)
        r, rows = go("missing", "OPEN", f.name)
        assert r.returncode and "h06 cannot run" in r.stderr and rows is None, r

        for decision in ("CLOSED", "INVALID"):
            _, rows = go(decision, decision)
            assert {r["phase"] for r in rows} == {"machine", "check", "route", "gate", "end"}, (
                decision
            )

        _, rows = go("open", "OPEN")
        assert not [r for r in rows if "failed" in r], [r for r in rows if "failed" in r][:2]
        assert rows[0]["builds"] == build and len(set(build.values())) == 6, "six different builds"
        assert rows.pop() == {"phase": "end", "records": len(rows)}
        got = [tuple(r[k] for k in ("phase", "layout", "arm", "file")) for r in rows[1:]]
        want = [(p, *c) for p in ("check", "route", "warm") for c in plan.checks()]
        want += [("gate", "default", a, "x4") for a in plan.ARMS]
        want += [("time", x, a, f) for r, f, x, a in plan.visits() if r == 0]
        assert sorted(got) == sorted(want), set(got) ^ set(want)
        phases = [g[0] for g in got]
        last = max(i for i, p in enumerate(phases) if p == "gate")
        assert set(phases[last + 1 :]) == {"warm", "time"}, "something was timed before the gate"
        for r in rows[1:]:
            assert (r["output_bytes"], r["hash"]) == output[r["file"]], r
            assert r["exe_sha256"] == build[f"{r['layout']}/{r['arm']}"], r
            assert r["phase"] == "route" or r["peak_kb"] > 0, r
            assert r["phase"] != "route" or r["fallback"] is False, r
            if r["phase"] == "gate":
                assert score.imc_bytes(r) == (2**20, 2**20), r["perf_lines"]
                assert len(score.counts(r)) == len(fp_run.IMC)
        s = score.score(rows)
        assert s["verdict"] == "INVALID" and any("not a full run" in x for x in s["reasons"]), s

    # over a file's rounds every arm takes every place equally often, in each layout
    for f, (_, _, n) in plan.FILES.items():
        mine = [(r, x, a) for r, g, x, a in plan.visits() if g == f]
        assert len(mine) == 6 * n and len(set(mine)) == 6 * n
        place = [(x, a, i % 3) for i, (_, x, a) in enumerate(mine)]
        assert {place.count(p) for p in set(place)} == {n // 3} and len(set(place)) == 18, f
    gate = [(a, i) for r in range(plan.GATE_ROUNDS) for i, a in enumerate(plan.order(plan.ARMS, r))]
    assert {gate.count(p) for p in set(gate)} == {plan.GATE_ROUNDS // 3} and len(set(gate)) == 9
    print(
        f"test_run.py: {len(got)} cells visited behind an open gate, none timed behind a closed one"
    )
    if absent:
        print(f"NOT CHECKED: the outputs of {' and '.join(absent)}; runs.bz2 took their place")


if __name__ == "__main__":
    main()
