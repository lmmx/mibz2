"""Dry validation of bench-safe-runs-i9, without a clock.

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
        """`cells`: {(stem, threads, layout or None): (ratio, MiB)} over the forecast gains."""
        cells = dict(cells)
        gains = {(s, t): 0.5 for s, t, _ in score.GAINS}

        def change(s, t, _, x):
            return cells.get((s, t, x), cells.get((s, t, None), (gains.get((s, t), 1.0), 0)))

        got = score.score(plan, grid(plan, change, noise))
        assert got["verdict"] == want, (want, cells, got["losses"], got["gains_missing"])
        return got

    assert not run("PASS")["notes"]
    for s, t, _ in score.GAINS:
        for ratio in (0.81, 1.0):
            assert run("STOP", {(s, t, None): (ratio, 0)})["gains_missing"] == [f"{s}@{t}T"]
        run("PASS", {(s, t, None): (0.79, 0)})
        run("STOP", {(s, t, "D"): (1.01, 0)})
    run("STOP", noise=0.8)
    for s in score.OUTPUT:
        for t in score.THREADS:
            at, gains = (s, t, None), (s, t, "stream") in score.GAINS
            wikidata = ("wikidata", t, None)
            if s != "wikidata":
                run("LOSS", {at: (1.06, 0)})
                run("LOSS", {at: (1.11, 0), wikidata: (0.7, 0)})
            if s not in ("wikidata", "text"):  # wikidata buys up to 10% at the same worker count
                want = "STOP" if gains else "PASS"
                assert run(want, {at: (1.09, 0), wikidata: (0.8, 0)})["notes"]
                run("LOSS", {at: (1.09, 0), wikidata: (0.97, 0)})
                assert run(want, {at: (1.04, 0)})["notes"]
            run("LOSS", {at: (0.5, 65)})
            run("LOSS", {at: (0.79, 5), wikidata: (0.97, 5 if at == wikidata else 0)})
            assert run("PASS", {at: (0.5, 5), wikidata: (0.9, 5 if at == wikidata else 0)})["notes"]
            if s == "wikidata":
                run("LOSS", {at: (1.01, 0)})
            for x in "DJ":  # a loss in one layout that the other hides
                if s == "wikidata":
                    run("LOSS", {at: (0.5, 0), (s, t, x): (1.01, 0)})
                if s == "text":
                    run("LOSS", {at: (0.9, 0), (s, t, x): (1.06, 0)})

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
        run = [m["ab"], "validate", "run", "target/safe-runs-dry.jsonl"]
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
    print("bench-safe-runs-i9:", digest, "dry run OK" if dry else "smoke OK")


if __name__ == "__main__":
    main(sys.argv[1:] == ["--dry"])
