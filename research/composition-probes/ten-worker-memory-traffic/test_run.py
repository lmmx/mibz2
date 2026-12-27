#!/usr/bin/env python3
"""The runner end to end with a stand-in `perf`, for a machine without the counters.

  test_run.py BINS.json SMALL.bz2

The stand-in honours `--delay=-1 --control fifo:CTL,ACK` and reports, as each event's value, how many
times the probe enabled it. So this shows that every registered cell and arm is visited, that each
counted call is bracketed once, and that the scorer refuses the short run for being short.
"""

import json
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import plan
import score
import tm_run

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
names, depth, cur = [], 0, ""
for ch in events + ",":
    depth += ch == "/"
    if ch == "," and depth % 2 == 0: names.append(cur); cur = ""
    else: cur += ch
for n in names:
    n = n.split("name=")[1].rstrip("/") if "name=" in n else n  # as perf prints a named raw event
    unit = os.environ.get("TEST_IMC_UNIT", "MiB") if "uncore" in n else ""
    print(f"{on[0] if ctl else 1},{unit},{n},1000000,100.00,,", file=sys.stderr)
sys.exit(r.returncode)
"""


def main():
    bins, small = sys.argv[1:3]
    with tempfile.TemporaryDirectory() as td:
        shim = os.path.join(td, "perf")
        with open(shim, "w") as f:
            f.write(PERF)
        os.chmod(shim, 0o755)
        env = dict(os.environ, PATH=td + os.pathsep + os.environ["PATH"])
        run = [sys.executable, "-B", "-I", os.path.join(HERE, "tm_run.py")]
        p = json.loads(
            subprocess.run(
                [*run, "probe"], env=env, check=True, capture_output=True, text=True
            ).stdout
        )
        assert p["imc"] and all(p["groups"][g] for g in plan.COUNT_GROUPS), p
        r = subprocess.run(
            [*run, "probe"], env=env | {"TEST_IMC_UNIT": ""}, capture_output=True, text=True
        )
        assert json.loads(r.stdout)["imc"] is False, "a memory count with no unit passed the probe"

        files, out = os.path.join(td, "corpora.json"), os.path.join(td, "counts.jsonl")
        with open(files, "w") as f:
            json.dump({c: small for c in plan.CORPORA if c != "x1"}, f)
        go = [*run, "run", "--out", out, "--bins", bins, "--corpora", files, "--smoke"]
        r = subprocess.run(go, env=env, capture_output=True, text=True)
        assert r.returncode and "x1 cannot run" in r.stderr and not os.path.exists(out), r
        with open(files, "w") as f:
            json.dump(dict.fromkeys(plan.CORPORA, small), f)
        subprocess.run(go, env=env, check=True)
        with open(out) as f:
            rows = [json.loads(x) for x in f]

        assert not [r for r in rows if "failed" in r], [r for r in rows if "failed" in r][:2]
        want = {(*k, a) for k, (arms, _) in plan.grid().items() for a in arms}
        got = [
            (r["phase"], r["group"], r["build"], r["corpus"], r["threads"], r["arm"])
            for r in rows
            if r["phase"] in ("time", "imc", "count")
        ]
        assert set(got) == want and len(got) == len(want), set(got) ^ want
        done = [(r["build"], r["arm"], r["corpus"]) for r in rows if r["phase"] == "verify"]
        assert sorted(done) == plan.verifications()
        assert len({r["fnv64"] for r in rows if r["phase"] == "verify"}) == 1, "the arms disagree"
        for r in rows:
            if r["phase"] in ("imc", "count"):
                c = score.counts(r)
                events = tm_run.IMC if r["phase"] == "imc" else tm_run.GROUPS[r["group"]]
                assert isinstance(c, dict) and len(c) == len(events), (c, r["perf_lines"])
                assert {v / (2**20 if r["phase"] == "imc" else 1) for v in c.values()} == {1}, c
        s = score.score(rows)
        assert s["verdict"] == "INVALID" and any("not a full run" in x for x in s["reasons"]), s

    # the order of each pair alternates over its own rounds, and every arm of three leads equally often
    for k, (_, _, _, arms, every) in enumerate(plan.TIME):
        if len(arms) == 2:
            first = [plan.order(arms, r // every + k)[0] for r in range(0, plan.TIME_ROUNDS, every)]
            assert first.count("base") * 2 == len(first) and first[0] != first[1]
    first = [plan.order(plan.IMC_ARMS, r)[0] for r in range(plan.IMC_ROUNDS)]
    assert {first.count(a) for a in plan.IMC_ARMS} == {plan.IMC_ROUNDS // 3}
    print(f"test_run.py: {len(got)} registered cells visited, each counted call bracketed once")


if __name__ == "__main__":
    main()
