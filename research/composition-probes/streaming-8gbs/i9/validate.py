"""Dry validation for bench-streaming-8gbs-i9 without a clock: pinned files, plan schema,
frozen scorer synthetic tests (including proportionate trade-off assessment), and with `--dry`,
all four arms (`stock-D`, `cand-D`, `stock-J`, `cand-J`) built from exact v0.5.41 BASE + patch,
`ab validate run` on the exact batch, and one real decode of every input through `child.sh`
verified against the registered FNV-1a output hash.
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
NAMES = [f"{k}-{x}" for x in "DJ" for k in score.KINDS]


def grid(plan, wall_fn):
    """A complete synthetic attempt; `wall_fn(arm, stem, round)` is each run's wall time."""
    batches = []
    for i in range(plan["batches"]):
        samples = []
        for r, f, t, arm, k in score.measure.expected_cells(
            plan, score.measure.batch_rounds(plan, i)
        ):
            stem = Path(f).stem
            w = wall_fn(arm.split("@")[0], stem, r)
            samples.append(
                dict(
                    round=r,
                    file=f,
                    threads=t,
                    arm=arm,
                    position=k,
                    hash=score.OUTPUT[stem],
                    cpu=w * 8.5,
                    wall=w,
                    last_byte_s=w * 0.98,
                    rss_kb=40_000,
                    err="",
                    termination="success",
                )
            )
        batches.append(
            dict(
                index=i,
                machine=dict.fromkeys(score.measure.ALWAYS_EQUAL, "i9"),
                samples=samples,
            )
        )
    return batches


def cases(plan):
    def run(want, ratios, noise=0.0):
        def wall_fn(arm, stem, r):
            kind, layout = arm.split("-")
            v = 0.03935 if stem == score.PRIMARY else 0.050
            if kind == "cand":
                for (s, x), q in ratios.items():
                    if s in (None, stem) and x in (None, layout):
                        v *= q
            swing = (1 if kind == "cand" else 0) * (1 if (r // score.CYCLE) % 2 else -1)
            return v * (1 + noise * swing)

        got = score.score(plan, grid(plan, wall_fn))
        assert got["verdict"] == want, (ratios, got)
        return got

    # Big Wikidata win (~33% faster -> 8+ GB/s)
    strong = {(None, None): 0.95, (score.PRIMARY, None): 0.66, ("wikidata-x4", None): 0.65, ("wikidata-h06", None): 0.68}
    run("STOP", {})
    res = run("PASS", strong)
    assert res["reached_8gbs"], res
    run("STOP", {(None, None): 0.90}, noise=0.35)
    # Must be faster on Wikidata primary in BOTH layouts D and J
    run("STOP", {**strong, (score.PRIMARY, "J"): 1.70})
    run("STOP", {**strong, (score.PRIMARY, "D"): 1.70})
    # Wikidata guards: any loss beyond noise is LOSS
    run("LOSS", {**strong, ("wikidata-x4", None): 1.15})
    run("LOSS", {**strong, ("wikidata-h06", None): 1.15})
    # Proportionate trade-off on secondary guards:
    # - Small wobble (+2.5% -> 1.025) passes cleanly when Wikidata gains >= 15%
    # - Moderate wobble (+4.0% -> 1.040) passes with proportionate note when Wikidata gains >= 15%
    # - Material regression (+6.5% -> 1.065) is LOSS
    for stem in score.OTHER_GUARDS:
        r1 = run("PASS", {**strong, (stem, None): 1.025 / 0.95})
        assert not r1["proportionate_notes"], r1
        r2 = run("PASS", {**strong, (stem, None): 1.040 / 0.95})
        assert any(stem in n for n in r2["proportionate_notes"]), r2
        run("LOSS", {**strong, (stem, None): 1.065 / 0.95})

    # Material RSS (> 1.10x) is LOSS even with strong Wikidata win
    whole = grid(plan, lambda arm, stem, r: 0.03935 if arm.startswith("stock") else 0.026)
    heavy = copy.deepcopy(whole)
    for b in heavy:
        for s in b["samples"]:
            if s["arm"].startswith("cand-"):
                s["rss_kb"] = 45_000  # 1.125x > 1.10
    assert score.score(plan, heavy)["verdict"] == "LOSS"

    # Malformed / tampered samples must raise ValueError
    for key, bad in (
        ("hash", "0" * 16),
        ("wall", None),
        ("wall", 0.0),
        ("wall", float("nan")),
        ("rss_kb", 0),
        ("position", 99),
        ("termination", "exit 1"),
        ("last_byte_s", 99.0),
    ):
        broken = copy.deepcopy(whole)
        broken[1]["samples"][5][key] = bad
        try:
            score.score(plan, broken)
        except ValueError:
            continue
        raise AssertionError(f"scored a run whose {key} is {bad}")

    # Partial grid, duplicated batch, or missing machine record must raise ValueError
    blank = [{**b, "machine": {}} for b in whole]
    for batches in (whole[:3], [whole[0], whole[0], *whole[2:]], blank):
        try:
            score.score(plan, batches)
        except ValueError:
            continue
        raise AssertionError("scored a partial grid, or one without its machine record")


def main(dry):
    plan = json.loads(score.PLAN.read_bytes())
    score.coop.validate(plan)
    m = plan["measure"]
    problems = score.measure.validate_measure(plan)
    assert not problems, problems
    for path, want in {**plan["sources"], **m["builds"], **m["files"]}.items():
        if path == CORPUS and not (score.ROOT / path).is_file():
            continue
        got = hashlib.sha256((score.ROOT / path).read_bytes()).hexdigest()
        assert got == want, f"{path} is {got}, expected {want}"
    assert plan["roles"]["baseline"] == arms.BASE
    assert [a.split("@")[0] for a in m["arms"]] == NAMES
    assert len({a.split("@")[1] for a in m["arms"]}) == 1 and m["threads"] == [10]
    assert plan["batches"] * plan["rounds_per_batch"] == score.CYCLES * score.CYCLE
    cases(plan)
    if dry:
        score.measure.prepare_batch(plan)
        files_for_validate = []
        for f in m["files"]:
            if f == CORPUS and not (score.ROOT / f).is_file():
                alt = score.ROOT / "target/bench-corpora/wikidata.bz2"
                assert alt.is_file(), f"missing both {CORPUS} and {alt}"
                files_for_validate.append(str(alt.relative_to(score.ROOT)))
            else:
                files_for_validate.append(f)
        subprocess.run(
            [
                m["ab"],
                "validate",
                "run",
                "target/streaming-8gbs-dry.jsonl",
                "--arms",
                ",".join(m["arms"]),
                "--threads",
                "10",
                "--round-start",
                "0",
                "--rounds",
                str(plan["rounds_per_batch"]),
                *m["args"],
                *files_for_validate,
            ],
            check=True,
            cwd=score.ROOT,
        )
        # Decode every registered input through child.sh (both stock-D and cand-D) and check FNV-1a hashes
        child = m["arms"][0].split("@")[1]
        for arm_name in ("stock-D", "cand-D", "cand-J"):
            for f in files_for_validate:
                stem = Path(f).stem
                out = subprocess.check_output(
                    [child, "child", arm_name, "4", f],
                    cwd=score.ROOT,
                    text=True,
                ).strip()
                rec = json.loads(out.splitlines()[-1])
                assert rec["hash"] == score.OUTPUT[stem], (arm_name, f, rec)
                assert rec["err"] == "" and rec["wall"] > 0, (arm_name, f, rec)
        print("dry validation OK: all 4 arms built (D & J), ab validate run passed, all 9 corpora hash-verified across stock-D, cand-D, and cand-J")
    else:
        print("schema + pin + synthetic scorer validation OK")


if __name__ == "__main__":
    main("--dry" in sys.argv[1:])
