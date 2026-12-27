"""The registration's dry checks, without a clock: pinned files, plan, scorer cases and, with
`--dry`, every arm built and `ab`'s own validation of the exact batches."""
import copy
import hashlib
import json
from pathlib import Path
import subprocess
import sys

import arms
import score

# Built by bench/corpus.sh, not tracked. Without it only the two inputs made of it go unchecked.
CORPUS = "corpora/wikidata.bz2"
NAMES = [f"{k}-{x}" for x in "DJ" for k in score.KINDS]


def grid(plan, api):
    """A complete synthetic attempt; `api(arm, stem, round)` is each run's time."""
    batches = []
    for i in range(plan["batches"]):
        samples = []
        for r, f, t, arm, k in score.measure.expected_cells(plan, score.measure.batch_rounds(plan, i)):
            stem = Path(f).stem
            samples.append(dict(round=r, file=f, threads=t, arm=arm, position=k, hash=score.OUTPUT[stem],
                                cpu=1.4, wall=1.0, read_s=0.02, verify_s=0.06, rss_kb=900_000, err="",
                                api_s=api(arm.split("@")[0], stem, r), termination="success"))
        batches.append(dict(index=i, machine=dict.fromkeys(score.measure.ALWAYS_EQUAL, "i9"), samples=samples))
    return batches


def cases(plan):
    def run(want, ratios, noise=0.0, model=None):
        """`ratios`: {(stem or None, layout or None): the new arm's time over stock's}."""
        def api(arm, stem, r):
            kind, layout = arm.split("-")
            v = 0.12
            for (s, x), q in ratios.items():
                if kind == "fused" and s in (None, stem) and x in (None, layout):
                    v *= q
            return v * (1 + noise * (kind == "fused") * (1 if (r // score.CYCLE) % 2 else -1))
        got = score.score(plan, grid(plan, api))
        assert got["verdict"] == want and model in (None, got["model"]), (ratios, got)

    good = {(None, None): 0.920}
    at = lambda ratio: ratio / 0.920  # (what brings a guard to `ratio`)
    run("STOP", {}, model="less than half arrived")
    run("PASS", good, model="carries")
    run("PASS", {(None, None): 0.97}, model="less than half arrived")
    run("STOP", good, noise=0.3)
    # faster in one layout only
    run("STOP", {**good, (None, "J"): 1.10})
    # a loss is never waived here
    for stem in score.WIKIDATA_GUARDS:
        run("LOSS", {**good, (stem, None): at(1.012)})
        run("PASS", {**good, (stem, None): at(0.995)})
    for stem in score.OTHER_GUARDS:
        run("LOSS", {**good, (stem, None): at(1.021)})
        run("PASS", {**good, (stem, None): at(1.010)})

    whole = grid(plan, lambda arm, stem, r: 0.12)
    heavy = copy.deepcopy(whole)
    for b in heavy:
        for s in b["samples"]:
            if s["arm"].startswith("fused-"):
                s["rss_kb"], s["api_s"] = 950_000, 0.11
    assert score.score(plan, heavy)["verdict"] == "LOSS"
    for key, bad in (("hash", "0" * 16), ("api_s", None), ("api_s", True), ("api_s", float("nan")), ("api_s", 2.0),
                     ("rss_kb", 0), ("position", 99), ("termination", "exit 1"), ("read_s", None)):
        broken = copy.deepcopy(whole)
        broken[0]["samples"][5][key] = bad
        try:
            score.score(plan, broken)
        except ValueError:
            continue
        raise AssertionError(f"scored a run whose {key} is {bad}")
    blank = [{**b, "machine": {}} for b in whole]
    for batches in ([], [whole[0], whole[0]], blank):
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
        assert got == want, f"{path} is {got}"
    assert plan["roles"]["baseline"] == arms.BASE and [a.split("@")[0] for a in m["arms"]] == NAMES
    assert len({a.split("@")[1] for a in m["arms"]}) == 1 and m["threads"] == [10]
    assert plan["batches"] * plan["rounds_per_batch"] == score.CYCLES * score.CYCLE
    cases(plan)
    if dry:
        score.measure.prepare_batch(plan)
        subprocess.run([m["ab"], "validate", "run", "target/fused-front-dry.jsonl",
                        "--arms", ",".join(m["arms"]), "--threads", "10", "--round-start", "0",
                        "--rounds", str(plan["rounds_per_batch"]), *m["args"], *m["files"]],
                       check=True, cwd=score.ROOT)
        # every input through the runner's own path, against the registered output
        for f in m["files"]:
            if not (score.ROOT / CORPUS).is_file() and Path(f).stem in ("wikidata", score.X4):
                print(f"no {CORPUS}: {f} not decoded")
                continue
            for name in NAMES:
                out = subprocess.run([m["arms"][0].split("@")[1], "child", name, "10", f], check=True,
                                     cwd=score.ROOT, capture_output=True, text=True).stdout
                assert json.loads(out.splitlines()[-1])["hash"] == score.OUTPUT[Path(f).stem], (name, f, out)
    print("bench-fused-front-i9 (a proposal):", score.coop.registration_digest(plan), "dry run" if dry else "smoke")


if __name__ == "__main__":
    main(sys.argv[1:] == ["--dry"])
