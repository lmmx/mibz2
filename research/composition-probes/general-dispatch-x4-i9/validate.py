"""Dry run of bench-general-dispatch-x4-i9 (README.md, the frozen registration), without timing.

Checks the cooperative plan and its `measure` grid, builds the pin's `ab` as the workstation
would (`measure.prepare`), then asks `ab validate run` to accept every registered arm, thread
count and file for every batch, with `child.sh` in its dry mode (GENERAL_DISPATCH_X4_DRY=1:
the arm accepted by the pin's ab; the four arm builds and the joined input are made on the
workstation, at `validate`, outside any run). Last, `score.py`'s rule is exercised on
synthetic records: identical arms MERGE only where the 8-core gain is shown, a regression
HOLDs, and a hash mismatch or a missing pair is INVALID.
"""

import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
RECIPE = "bench-general-dispatch-x4-i9"
REG = ROOT / "bench/cooperative" / (RECIPE + ".json")
sys.path.insert(0, str(ROOT / "bench"))
sys.path.insert(0, str(ROOT / "frontier/tools"))
import cooperative as coop  # noqa: E402
import coop_measure as cm  # noqa: E402
import experiment_lifecycle as lifecycle  # noqa: E402


def base_commit():
    """`child.sh`'s BASE, read from the script rather than restated"""
    for line in (HERE / "child.sh").read_text().splitlines():
        if line.startswith("BASE="):
            return line.split("=", 1)[1].strip()
    raise ValueError("child.sh names no BASE")


def main():
    plan = json.loads(REG.read_bytes())
    errs = lifecycle.validate_registration(plan) + cm.validate_measure(plan)
    if errs:
        raise ValueError(errs)
    coop.validate(plan)
    if plan["roles"].get("baseline") != base_commit():
        raise ValueError("the plan's baseline role is not child.sh's BASE")
    m = plan["measure"]
    cm.prepare_batch(plan)
    env = {**os.environ, "GENERAL_DISPATCH_X4_DRY": "1"}
    for batch in range(plan["batches"]):
        rounds = cm.batch_rounds(plan, batch)
        argv = [
            m["ab"],
            "validate",
            "run",
            "target/general-dispatch-x4-validation.jsonl",
            "--arms",
            ",".join(m["arms"]),
            "--threads",
            ",".join(map(str, m["threads"])),
            "--rounds",
            str(len(rounds)),
            "--round-start",
            str(rounds.start),
            *m["args"],
            *m["files"],
        ]
        subprocess.run(argv, cwd=ROOT, check=True, env=env)
    score_smoke()


def score(rows):
    tmp = ROOT / "target/general-dispatch-x4-score-smoke.jsonl"
    tmp.parent.mkdir(exist_ok=True)
    tmp.write_text("".join(json.dumps(r) + "\n" for r in rows))
    return subprocess.run(
        [sys.executable, "-B", str(HERE / "score.py"), str(tmp)], capture_output=True, text=True
    )


def rows(wall):
    out = []
    for build in ("default", "jcc32"):
        for side in ("cand", "master"):
            for t in (4, 6, 8, 10, 12, 16, 20):
                for rnd in range(18):
                    out.append(
                        {
                            "arm": f"{side}-{build}@child.sh",
                            "corpus": "wikidata-x4",
                            "threads": t,
                            "round": rnd,
                            "hash": "h",
                            "wall": wall(side, build, t, rnd),
                            "termination": "success",
                            "err": "",
                        }
                    )
    return out


def score_smoke():
    noise = lambda rnd: 1.0 + 0.002 * (rnd % 3)  # noqa: E731
    same = score(rows(lambda s, b, t, r: noise(r)))
    if same.returncode or "VERDICT: HOLD" not in same.stdout:
        raise ValueError(f"identical arms must HOLD (no 8-core gain): {same.stdout[-300:]}")
    gain = score(rows(lambda s, b, t, r: noise(r) * (0.95 if s == "cand" and t == 16 else 1.0)))
    if gain.returncode or "VERDICT: MERGE" not in gain.stdout:
        raise ValueError(f"the 8-core gain alone must MERGE: {gain.stdout[-300:]}")
    worse = score(
        rows(
            lambda s, b, t, r: (
                noise(r)
                * (0.95 if s == "cand" and t == 16 else 1.03 if s == "cand" and t == 6 else 1.0)
            )
        )
    )
    if worse.returncode or "VERDICT: HOLD" not in worse.stdout or "REGRESSION" not in worse.stdout:
        raise ValueError(f"a regression must HOLD: {worse.stdout[-300:]}")
    bad = rows(lambda s, b, t, r: noise(r))
    bad[0]["hash"] = "other"
    if score(bad).returncode == 0:
        raise ValueError("score.py accepted a hash mismatch")
    if score(bad[1:]).returncode == 0:
        raise ValueError("score.py accepted an unpaired round")


if __name__ == "__main__":
    main()
