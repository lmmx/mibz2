#!/usr/bin/env python3
"""The dry run of `bench-recalibrate-model-i9 TARGET REFERENCE MODES` (bench/ab_recipe_ci.py).

The queue row must pin both releases to their tags' commits. Both are built as the run builds them,
every mode decodes a file made here to what Python's bzip2 says it holds, and the count of its input
agrees. (The run's own files need lbzip2 to be made, which a runner lacks; the run and the ledger check
those files' digests and counts.) The target's ledger must be there, for its commit and under these stage rules: it says
that the rules know the code of this release. The recalibration's own tests run too. `perf` itself is not tried: a runner has no counters."""

from __future__ import annotations

import bz2
import json
import random
import struct
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path[:0] = [str(HERE), str(ROOT / "bench")]
import measure  # noqa: E402
import release_plan_validate as rows  # noqa: E402

RECIPE = "bench-recalibrate-model-i9"


def trial(work: Path) -> tuple[Path, dict]:
    """A file of a dozen blocks of made-up words, and what plan.json would say of it."""
    rng = random.Random(41)
    words = ["".join(rng.choices("etaoinshrdlu", k=rng.randint(2, 9))) for _ in range(5000)]
    data = " ".join(rng.choices(words, k=1_700_000)).encode()
    path = work / "trial.bz2"
    path.write_bytes(bz2.compress(data))
    h = 0xCBF29CE484222325  # driver.rs's hash: FNV-1a over 8-byte words, the last filled with zeros
    for (word,) in struct.iter_unpack("<Q", data + bytes(-len(data) % 8)):
        h = (h ^ word) * 0x100000001B3 & (1 << 64) - 1
    return path, {"out": len(data), "hash": f"{h ^ len(data):016x}"}


def main() -> None:
    target, reference, modes = sys.argv[1:4]
    names = list(measure.PLAN["modes"]) if modes == "all" else modes.split("+")
    if set(names) - set(measure.PLAN["modes"]):
        raise SystemExit(f"{RECIPE}: no such mode in {modes}")
    found = [refs for args, refs in rows.queue_rows((ROOT / "bench/workstation-queue.txt").read_text(), RECIPE) if args == f"{target},{reference},{modes}"]
    if len(found) != 1:
        raise SystemExit(f"{RECIPE}: {len(found)} queue rows with args={target},{reference},{modes}")
    for tag in (target, reference):
        pin, got = found[0].get(tag, ""), rows.resolve(ROOT, tag)
        if pin != got:
            raise SystemExit(f"{RECIPE}: {tag} is {got}, the queue row pins {pin or 'nothing'}")
    ledger = json.loads((HERE.parent / "calibrations" / target / "ledger.json").read_text())
    if ledger["commit"] != found[0][target] or ledger["stages_sha256"] != measure.sha256(HERE / "stages.py"):
        raise SystemExit(f"{RECIPE}: {target}'s ledger is of another commit or other stage rules: just recalibrate-ledger {target}")
    measure.subprocess.run([sys.executable, "-B", str(HERE / "test_recalibration.py")], check=True)
    (ROOT / "target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=measure.ROOT / "target") as t:
        work = Path(t)
        try:
            path, measure.PLAN["files"]["trial"] = trial(work)
            files = {"trial": path}
            counts, want = measure.count(work, files)["trial"], measure.PLAN["files"]["trial"]
            if counts["out"] != want["out"] or counts["bytes"] != path.stat().st_size or counts["blocks"] < 10:
                raise SystemExit(f"{RECIPE}: counts.rs miscounts the trial file: {counts}")
            for tag in (target, reference):
                tree = measure.build(tag, work / "trees")
                run = measure.Runner(work, files, None, 0)
                for m in names if tag == target else measure.reference_modes(names):
                    run.check(measure.sh(*run.command(tree, m, "trial", free=tag == reference)), "trial")
                    print(f"{tag} {m}: the right output", flush=True)
        finally:
            for tag in (target, reference):
                measure.subprocess.run(["git", "-C", str(ROOT), "worktree", "remove", "--force", str(work / "trees" / tag)], capture_output=True)
    print(f"{RECIPE}: {target} against {reference}, {'+'.join(names)}: valid")


if __name__ == "__main__":
    main()
