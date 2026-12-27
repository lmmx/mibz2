#!/usr/bin/env python3
"""The runner end to end with a stand-in `perf`, for a machine without the counters.

  test_run.py BINS.json FILES.json

FILES.json has the nine real inputs. The stand-in honours `--delay=-1 --control fifo:CTL,ACK` and
reports, as each event's value, how many times the probe enabled it. So this shows that a closed or
invalid gate leaves nothing timed, that an open one leads to every registered cell and arm, that each
counted call is bracketed once, that every output is the registered one, and that the scorer refuses
the short run for being short. It reads no time.
"""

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

PERF = r"""#!/usr/bin/env python3
import os, subprocess, sys, threading
a = sys.argv[1:]
ctl, events, cmd = None, "", a[a.index("--") + 1:]
for i, x in enumerate(a[:a.index("--")]):
    if x == "--control": ctl = a[i + 1][5:].split(",")
    if x == "-e": events = a[i + 1]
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


def main():
    bins, files = sys.argv[1:3]
    with tempfile.TemporaryDirectory() as td:
        with open(os.path.join(td, "perf"), "w") as f:
            f.write(PERF)
        os.chmod(f.name, 0o755)
        env = dict(os.environ, PATH=td + os.pathsep + os.environ["PATH"])
        run = [sys.executable, "-B", "-I", os.path.join(HERE, "fp_run.py")]

        def machine(**more):
            r = subprocess.run([*run, "machine"], env=env | more, check=True, capture_output=True, text=True)
            return json.loads(r.stdout)["imc"]

        assert machine() is True and machine(TEST_IMC_UNIT="") is False

        def go(name, gate, files=files):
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

        # a missing input stops it before anything is measured
        with open(files) as f:
            some = {k: v for k, v in json.load(f).items() if k != "h06"}
        with open(os.path.join(td, "some.json"), "w") as f:
            json.dump(some, f)
        r, rows = go("missing", "OPEN", f.name)
        assert r.returncode and "h06 cannot run" in r.stderr and rows is None, r

        for decision in ("CLOSED", "INVALID"):
            _, rows = go(decision, decision)
            assert {r["phase"] for r in rows} == {"machine", "check", "route", "gate"}, decision

        _, rows = go("open", "OPEN")
        assert not [r for r in rows if "failed" in r], [r for r in rows if "failed" in r][:2]
        got = [tuple(r[k] for k in ("phase", "layout", "arm", "file")) for r in rows[1:]]
        want = [(p, *c) for p in ("check", "route", "warm") for c in plan.checks()]
        want += [("gate", "default", a, "x4") for a in plan.ARMS]
        want += [("time", x, a, f) for r, f, x, a in plan.visits() if r == 0]
        assert sorted(got) == sorted(want), set(got) ^ set(want)
        phases = [g[0] for g in got]
        last = max(i for i, p in enumerate(phases) if p == "gate")
        assert set(phases[last + 1 :]) == {"warm", "time"}, "something was timed before the gate"
        for r in rows[1:]:
            assert (r["output_bytes"], r["hash"]) == plan.FILES[r["file"]][:2], r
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
    print(f"test_run.py: {len(got)} cells visited behind an open gate, none timed behind a closed one")


if __name__ == "__main__":
    main()
