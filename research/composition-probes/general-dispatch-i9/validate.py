"""Dry run of bench-general-dispatch-i9 (README.md, the frozen registration), without timing.

Checks the cooperative plan and its `measure` grid, builds the pin's `ab` as the workstation
would (`measure.prepare`), fetches the master arms' base commit if this checkout lacks it (a
shallow CI clone; `child.sh` archives it), then asks `ab validate run` to accept every
registered arm, thread count and file for every batch: each arm's `child.sh validate` builds
or reuses its executable and accepts the arm. It runs no decode and changes none of the
registered paths, so the pin equality the plan requires still holds. Last, `score.py`'s rule
is exercised on synthetic records.
"""

import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
RECIPE = "bench-general-dispatch-i9"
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


def ensure(commit):
    if subprocess.run(["git", "cat-file", "-e", f"{commit}^{{commit}}"], cwd=ROOT).returncode:
        subprocess.run(
            ["git", "fetch", "--no-tags", "--depth=1", "origin", commit], cwd=ROOT, check=True
        )


def main():
    plan = json.loads(REG.read_bytes())
    errs = lifecycle.validate_registration(plan) + cm.validate_measure(plan)
    if errs:
        raise ValueError(errs)
    coop.validate(plan)
    if plan["roles"].get("baseline") != base_commit():
        raise ValueError("the plan's baseline role is not child.sh's BASE")
    ensure(base_commit())
    m = plan["measure"]
    cm.prepare_batch(plan)
    for batch in range(plan["batches"]):
        rounds = cm.batch_rounds(plan, batch)
        argv = [
            m["ab"],
            "validate",
            "run",
            "target/general-dispatch-validation.jsonl",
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
        subprocess.run(argv, cwd=ROOT, check=True)
    score_smoke()


def score_smoke():
    """`score.py` on synthetic records: identical arms score 1.0, and a hash mismatch is
    INVALID (the frozen rule's two failure modes, not its thresholds)"""
    tmp = ROOT / "target/general-dispatch-score-smoke.jsonl"
    arms = ["general-stream", "older-stream", "general-whole", "older-whole",
            "master-stream", "master-whole"]
    corpora = ["wikidata", "wikidata-x4", "text", "random"]
    rows = []
    for rnd in range(8):
        for arm in arms:
            for corpus in corpora:
                for t in (4, 6, 8, 10, 12, 16, 20):
                    rows.append({"arm": arm + "@child.sh", "corpus": corpus, "threads": t,
                                 "round": rnd, "wall": 1.0 + 0.001 * (rnd % 3),
                                 "hash": "h-" + corpus, "termination": "success"})
    tmp.write_text("".join(json.dumps(r) + "\n" for r in rows))
    out = subprocess.run([sys.executable, "-B", str(HERE / "score.py"), str(tmp)],
                         capture_output=True, text=True)
    if out.returncode or "INVALID" in out.stdout:
        raise ValueError(f"score.py on identical arms: {out.returncode} {out.stdout[-400:]}")
    rows[0]["hash"] = "different"
    tmp.write_text("".join(json.dumps(r) + "\n" for r in rows))
    out = subprocess.run([sys.executable, "-B", str(HERE / "score.py"), str(tmp)],
                         capture_output=True, text=True)
    if "INVALID" not in (out.stdout + out.stderr):
        raise ValueError("score.py accepted a hash mismatch")


if __name__ == "__main__":
    main()
