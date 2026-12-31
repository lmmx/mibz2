"""Dry validation for bench-p-fused-z-0540-i9 without a clock: pinned files, plan schema,
frozen scorer synthetic tests, and with `--dry`, all four arms built from BASE + patch,
machine-code parity verified on both D and J layouts, `ab validate run` on the exact batch,
and one decode of every input through `child.sh` verified against the registered output hash.
"""

import copy
import hashlib
import json
from pathlib import Path
import subprocess
import sys

import arms
import machine_code
import score

CORPUS = "corpora/wikidata.bz2"
NAMES = [f"{k}-{x}" for x in "DJ" for k in score.KINDS]


def grid(plan, api):
    """A complete synthetic attempt; `api(arm, stem, round)` is each run's time."""
    batches = []
    for i in range(plan["batches"]):
        samples = []
        for r, f, t, arm, k in score.measure.expected_cells(
            plan, score.measure.batch_rounds(plan, i)
        ):
            stem = Path(f).stem
            samples.append(
                dict(
                    round=r,
                    file=f,
                    threads=t,
                    arm=arm,
                    position=k,
                    hash=score.OUTPUT[stem],
                    cpu=1.4,
                    wall=1.0,
                    read_s=0.02,
                    verify_s=0.06,
                    rss_kb=900_000,
                    err="",
                    api_s=api(arm.split("@")[0], stem, r),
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
        """`ratios`: {(stem or None, layout or None): z time over stock time}."""

        def api(arm, stem, r):
            kind, layout = arm.split("-")
            v = 0.12
            if kind == "z":
                for (s, x), q in ratios.items():
                    if s in (None, stem) and x in (None, layout):
                        v *= q
            swing = (1 if kind == "z" else 0) * (1 if (r // score.CYCLE) % 2 else -1)
            return v * (1 + noise * swing)

        got = score.score(plan, grid(plan, api))
        assert got["verdict"] == want, (ratios, got)

    good = {(None, None): 0.90}
    run("STOP", {})
    run("PASS", good)
    run("STOP", good, noise=0.35)
    # Must be faster in BOTH layouts D and J
    run("STOP", {**good, (score.X4, "J"): 1.15})
    run("STOP", {**good, (score.X4, "D"): 1.15})
    # Wikidata guards: any loss beyond noise (pooled CI low > 1) is LOSS
    run("LOSS", {**good, ("wikidata", None): 1.15})
    run("LOSS", {**good, ("wikidata-h06", None): 1.15})
    # Secondary guards: <= 1.5% is inside delegated envelope (PASS); > 1.5% beyond noise is LOSS
    for stem in score.OTHER_GUARDS:
        run("PASS", {**good, (stem, None): 1.12})  # 0.90 * 1.12 = 1.008 <= 1.015
        run("LOSS", {**good, (stem, None): 1.14})  # 0.90 * 1.14 = 1.026 > 1.015

    # Peak RSS > 1.05 is LOSS even when x4 is faster
    whole = grid(plan, lambda arm, stem, r: 0.12)
    heavy = copy.deepcopy(whole)
    for b in heavy:
        for s in b["samples"]:
            if s["arm"].startswith("z-"):
                s["rss_kb"], s["api_s"] = 950_000, 0.105
    assert score.score(plan, heavy)["verdict"] == "LOSS"

    # Malformed / tampered samples must raise ValueError
    for key, bad in (
        ("hash", "0" * 16),
        ("api_s", None),
        ("api_s", True),
        ("api_s", float("nan")),
        ("api_s", 2.0),
        ("rss_kb", 0),
        ("position", 99),
        ("termination", "exit 1"),
        ("read_s", None),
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
        subprocess.run(
            [
                m["ab"],
                "validate",
                "run",
                "target/p-fused-z-0540-dry.jsonl",
                "--arms",
                ",".join(m["arms"]),
                "--threads",
                "10",
                "--round-start",
                "0",
                "--rounds",
                str(plan["rounds_per_batch"]),
                *m["args"],
                *m["files"],
            ],
            check=True,
            cwd=score.ROOT,
        )
        cache = score.ROOT / "target/p-fused-z-0540-i9"
        for layout in ("D", "J"):
            machine_code.check_pair(
                str(cache / f"stock-{layout}/ab"),
                str(cache / f"z-{layout}/ab"),
            )
        # Decode every input through the runner's own path (both stock-D and z-D) against registered hashes
        child = m["arms"][0].split("@")[1]
        for arm_name in ("stock-D", "z-D"):
            for f in m["files"]:
                if not (score.ROOT / CORPUS).is_file() and Path(f).stem in ("wikidata", score.X4):
                    print(f"no {CORPUS}: {f} not decoded")
                    continue
                out = subprocess.run(
                    [child, "child", arm_name, "10", f],
                    check=True,
                    cwd=score.ROOT,
                    capture_output=True,
                    text=True,
                ).stdout
                assert json.loads(out.splitlines()[-1])["hash"] == score.OUTPUT[Path(f).stem], (
                    arm_name,
                    f,
                    out,
                )
    print(
        "bench-p-fused-z-0540-i9:",
        score.coop.registration_digest(plan),
        "dry run" if dry else "smoke",
    )


if __name__ == "__main__":
    main(sys.argv[1:] == ["--dry"])
