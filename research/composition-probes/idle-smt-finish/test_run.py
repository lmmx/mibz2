#!/usr/bin/env python3
"""The runner end to end on one small file, every registered cell and arm.

  test_run.py GRID BINS.json SMALL.bz2

It shows that each cell runs, that the arms agree on the bytes, that each arm of `smt` has the threads and
the placement it is registered with, and that the scorer refuses the short run for being short. The pairs of
CPUs are pretended (two of them, from whatever CPUs there are), so nothing here says anything about time.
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


def main():
    grid, bins, small = sys.argv[1:4]
    with tempfile.TemporaryDirectory() as td:
        out = os.path.join(td, "counts.jsonl")
        go = [sys.executable, "-B", "-I", os.path.join(HERE, "runner.py"), grid, "--smoke"]
        go += ["--out", out, "--bins", bins, "--corpora", td]
        for c in plan.CORPORA:
            if c != "x4":
                os.symlink(os.path.abspath(small), os.path.join(td, plan.FILES.get(c, c) + ".bz2"))
        r = subprocess.run(go, capture_output=True, text=True)
        assert r.returncode and "x4 cannot run" in r.stderr and not os.path.exists(out), r
        os.symlink(os.path.abspath(small), os.path.join(td, "wikidata-x4.bz2"))
        subprocess.run(go, check=True)
        with open(out) as f:
            rows = [json.loads(x) for x in f]
    failed = [r for r in rows if "failed" in r]
    assert not failed, failed[:2]
    for phase in ("verify", "time"):
        got = [(r["build"], r["arm"], r["corpus"]) for r in rows if r["phase"] == phase]
        assert sorted(got) == sorted(plan.verifications(grid)), phase
    assert len({r["fnv64"] for r in rows if r["phase"] == "verify"}) == 1, "the arms disagree"
    if grid == "lifecycle":
        # A machine under eight cores never takes the direct route by itself, so it is asked for by name.
        want = next(r["fnv64"] for r in rows if r["phase"] == "verify")
        with open(bins) as f:
            exes = json.load(f)
        for name, exe in exes.items():
            for threads in ("1", "3", "10"):
                go = [exe, small, threads, "--direct", "--verify"]
                r = json.loads(
                    subprocess.run(go, capture_output=True, text=True, check=True).stdout
                )
                assert r["direct"] and not r["refused"] and r["fnv64"] == want, (name, threads, r)
    if grid == "smt":
        for r in rows:
            if r["phase"] == "machine" or r["arm"] == "ship":
                continue
            want = [min(x, 2) for x in plan.SMT_SHAPE[r["arm"]][:2]]
            pinned = sum(want) if plan.SMT_SHAPE[r["arm"]][2] else 0
            assert [r["planners"], r["finishers"]] == want, r
            # (a second epoch, where a file outgrows its estimate, pins its new threads again)
            assert (
                r["pinned"] % pinned == 0 and r["pinned"] >= pinned if pinned else r["pinned"] == 0
            ), r
            assert r["planned"] == r["blocks"] and r["peak_buffers"] <= 4 * want[0], r
            assert r["pretend"], r
            assert r["finishers"] or not r["finished_by_finishers"], r
    s = score.score(grid, rows)
    assert s["verdict"] == "INVALID" and any("not a full run" in x for x in s["reasons"]), s
    print(f"test_run.py: {len(plan.verifications(grid))} cells and arms of {grid} visited")


if __name__ == "__main__":
    main()
