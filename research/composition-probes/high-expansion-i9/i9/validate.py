"""Dry validation of bench-high-expansion-i9, without a clock.

Checks the pinned files, the plan and the frozen scorer on synthetic grids. With `--dry`, also the four binaries built from the pinned
commits, `ab validate run` on a batch, and a real decode of every input by every arm.
"""

import copy
import hashlib
import json
from pathlib import Path
import subprocess
import sys

import arms
import score

CORPUS = "corpora/wikidata.bz2"


def grid(plan, change=None, noise=0.0):
    """A whole synthetic attempt; `change(stem, threads, way, layout)` gives (wall ratio, MiB)."""
    batches = []
    for i in range(plan["batches"]):
        samples = []
        for r, f, t, arm, k in score.measure.expected_cells(
            plan, score.measure.batch_rounds(plan, i)
        ):
            stem, (kind, way, layout) = Path(f).stem, arm.split("@")[0].split("-")
            ratio, more = (1.0, 0.0)
            if kind == "cand":
                ratio, more = change(stem, t, way, layout)
                ratio *= 1 + noise * (1 if (r // score.CYCLE) % 2 else -1)
            samples.append(
                dict(
                    round=r, file=f, threads=t, arm=arm, position=k, hash=score.OUTPUT[stem],
                    cpu=0.3, wall=0.05 * ratio, last_byte_s=None, rss_kb=round(1024 * (40 + more)),
                    err="", termination="success",
                )
            )  # fmt: skip
        machine = dict.fromkeys(score.measure.ALWAYS_EQUAL, "i9")
        batches.append(dict(index=i, machine=machine, samples=samples))
    return batches


def cases(plan):
    """Each clause of the rule, on a grid either side of it."""

    def run(want, cells=(), noise=0.0):
        """`cells`: {(stem, threads, way, layout or None): (ratio, MiB)} over the forecast gains."""
        cells = dict(cells)

        def change(s, t, w, x):
            gains = {score.ONE_WORKER: 0.57, **dict.fromkeys(score.EXPANSION, 0.5)}
            return cells.get((s, t, w, x), cells.get((s, t, w, None), (gains.get((s, t, w), 1), 0)))

        got = score.score(plan, grid(plan, change, noise))
        assert got["verdict"] == want, (want, cells, got["losses"], got["gains_missing"])
        return got

    assert not run("PASS")["notes"]
    for cell in [score.ONE_WORKER, *score.EXPANSION]:
        assert len(run("STOP", {(*cell, None): (1.0, 0)})["gains_missing"]) == 1
    run("STOP", {(*score.ONE_WORKER, None): (0.96, 0)})
    run("PASS", {(*score.ONE_WORKER, None): (0.94, 0)})
    for x in "DJ":
        run("STOP", {(*score.ONE_WORKER, x): (1.01, 0)})
    run("STOP", noise=0.8)
    for s in score.OUTPUT:
        for t in score.THREADS:
            for w in score.LAYOUTS:
                at = (s, t, w, None)
                run("LOSS", {at: (1.06, 0)})
                run("LOSS", {at: (0.5, 5)})
                run("PASS", {at: (0.5, 3)})
                if s == "wikidata":
                    run("LOSS", {at: (1.01, 0)})
                elif (s, t, w) not in score.EXPANSION:
                    # the whole-output call has the Wikidata gain that buys a text loss; the
                    # stream has none
                    noted = s != "text" or w == "whole"
                    assert not noted or run("PASS", {at: (1.04, 0)})["notes"]
                    noted or run("LOSS", {at: (1.01, 0)})

    whole = grid(plan, lambda s, t, w, x: (0.5, 0.0))
    tampered = [("hash", "0" * 16), ("wall", None), ("wall", 0.0), ("wall", float("nan"))]
    tampered += [("cpu", 0), ("rss_kb", 0), ("position", 99), ("termination", "exit 1")]
    bad = []
    for key, value in tampered:
        broken = copy.deepcopy(whole)
        broken[1]["samples"][5][key] = value
        bad.append(broken)
    bad += [whole[:1], [whole[0], whole[0]], [{**b, "machine": {}} for b in whole]]
    for batches in bad:
        try:
            score.score(plan, batches)
        except ValueError:
            continue
        raise AssertionError("scored a tampered or partial grid")


def main(dry):
    """Check the registration, and with `dry` its builds and every decode."""
    plan = json.loads(score.PLAN.read_bytes())
    score.coop.validate(plan)
    m = plan["measure"]
    problems = score.measure.validate_measure(plan)
    assert not problems, problems
    here = (score.ROOT / CORPUS).is_file()
    for path, want in {**plan["sources"], **m["builds"], **m["files"]}.items():
        if path != CORPUS or here:
            got = hashlib.sha256((score.ROOT / path).read_bytes()).hexdigest()
            assert got == want, f"{path} is {got}, expected {want}"
    assert plan["roles"] == {"baseline": arms.STOCK, "candidate": arms.CAND}
    assert {n: h for n, (_, h) in arms.INPUTS.items()} == score.OUTPUT
    assert set(score.OUTPUT) == {Path(f).stem for f in m["files"]}
    assert tuple(a.split("@")[0] for a in m["arms"]) == score.ARMS
    assert m["threads"] == list(score.THREADS)
    assert plan["batches"] * plan["rounds_per_batch"] == score.CYCLES * score.CYCLE
    cases(plan)
    if dry:
        score.measure.prepare_batch(plan)
        run = [m["ab"], "validate", "run", "target/high-expansion-dry.jsonl"]
        run += ["--arms", ",".join(m["arms"]), "--threads", ",".join(map(str, m["threads"]))]
        run += ["--round-start", "0", "--rounds", str(plan["rounds_per_batch"])]
        subprocess.run([*run, *m["args"], *m["files"]], check=True, cwd=score.ROOT)
        for arm in m["arms"]:
            name, child = arm.split("@")
            for t in score.THREADS:
                for f in m["files"]:
                    stem = Path(f).stem
                    if stem == "wikidata" and not here:
                        continue
                    out = subprocess.check_output(
                        [child, "child", name, str(t), f], cwd=score.ROOT, text=True
                    )
                    rec = json.loads(out.splitlines()[-1])
                    assert rec["hash"] == score.OUTPUT[stem] and not rec["err"], (arm, t, f, rec)
    digest = score.coop.registration_digest(plan)
    print("bench-high-expansion-i9:", digest, "dry run OK" if dry else "smoke OK")


if __name__ == "__main__":
    main(sys.argv[1:] == ["--dry"])
