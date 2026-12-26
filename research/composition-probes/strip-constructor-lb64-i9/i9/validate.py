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
    def run(want, constructor, ratios, noise=0.0):
        """`ratios`: {(kind, stem or None, layout or None): time over stock's}."""
        def api(arm, stem, r):
            kind, layout = arm.split("-")
            v = 0.12
            for (k, s, x), q in ratios.items():
                if k == kind and s in (None, stem) and x in (None, layout):
                    v *= q
            swing = {"stock": 0, "b2v9": -1}.get(kind, 1) * (1 if (r // score.CYCLE) % 2 else -1)
            return v * (1 + noise * swing)
        got = score.score(plan, grid(plan, api))["verdicts"]
        shown = [got[k]["verdict"] for k in ("h81", "b2v9", "lb64")]
        assert (shown, got["constructor"]) == (want, constructor), (ratios, got)

    good = {("h81", None, None): 0.98, ("b2v9", None, None): 0.976, ("lb64", None, None): 0.965}
    h06 = "wikidata-h06"
    run(["STOP"] * 3, None, {})
    run(["PASS"] * 3, "b2v9", good)
    run(["STOP"] * 3, None, good, noise=0.2)
    # LB64 goes forward only on the b2v9 it was measured on: not on H81, nor without a constructor
    run(["PASS", "PASS", "WAITS"], "h81", {**good, ("h81", None, None): 0.97})
    slow = {("h81", None, None): 1.06, ("b2v9", None, None): 1.06, ("lb64", None, None): 0.965}
    run(["STOP", "STOP", "WAITS"], None, slow)
    run(["PASS", "PASS", "STOP"], "b2v9", {**good, ("lb64", None, "J"): 1.02})
    # H81 a little ahead: it is taken unless LB64, measured only on b2v9, passes too
    near = {**good, ("h81", None, None): 0.9755}
    run(["PASS", "PASS", "STOP"], "h81", {**near, ("lb64", None, "J"): 1.02}, noise=0.004)
    run(["PASS"] * 3, "b2v9", near, noise=0.004)
    # h06 against b2v9, not only against stock: LB64's known weakness is a loss, never waived
    run(["PASS", "PASS", "LOSS"], "b2v9", {**good, ("lb64", h06, None): 1.014})
    run(["PASS", "LOSS", "WAITS"], "h81", {**good, ("b2v9", "wikidata", None): 1.03})
    run(["PASS", "LOSS", "WAITS"], "h81", {**good, ("b2v9", h06, None): 1.05})
    for stem in score.OTHER_GUARDS:
        run(["PASS", "LOSS", "WAITS"], "h81", {**good, ("b2v9", stem, None): 1.045})
        run(["PASS"] * 3, "b2v9", {**good, ("b2v9", stem, None): 1.035})

    whole = grid(plan, lambda arm, stem, r: 0.12)
    heavy = copy.deepcopy(whole)
    for b in heavy:
        for s in b["samples"]:
            if s["arm"].startswith("b2v9"):
                s["rss_kb"], s["api_s"] = 950_000, 0.11
    assert score.score(plan, heavy)["verdicts"]["b2v9"]["verdict"] == "LOSS"
    for key, bad in (("hash", "0" * 16), ("api_s", None), ("api_s", True), ("api_s", float("nan")), ("api_s", 2.0),
                     ("rss_kb", 0), ("position", 99), ("termination", "exit 1"), ("read_s", None)):
        broken = copy.deepcopy(whole)
        broken[1]["samples"][5][key] = bad
        try:
            score.score(plan, broken)
        except ValueError:
            continue
        raise AssertionError(f"scored a run whose {key} is {bad}")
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
        assert got == want, f"{path} is {got}"
    assert plan["roles"]["baseline"] == arms.BASE and [a.split("@")[0] for a in m["arms"]] == NAMES
    assert len({a.split("@")[1] for a in m["arms"]}) == 1 and m["threads"] == [10]
    assert plan["batches"] * plan["rounds_per_batch"] == score.CYCLES * score.CYCLE
    cases(plan)
    if dry:
        score.measure.prepare_batch(plan)
        subprocess.run([m["ab"], "validate", "run", "target/strip-constructor-lb64-dry.jsonl",
                        "--arms", ",".join(m["arms"]), "--threads", "10", "--round-start", "0",
                        "--rounds", str(plan["rounds_per_batch"]), *m["args"], *m["files"]],
                       check=True, cwd=score.ROOT)
        # every input through the runner's own path, against the registered output
        for f in m["files"]:
            if not (score.ROOT / CORPUS).is_file() and Path(f).stem in ("wikidata", score.X4):
                print(f"no {CORPUS}: {f} not decoded")
                continue
            out = subprocess.run([m["arms"][0].split("@")[1], "child", NAMES[0], "10", f], check=True,
                                 cwd=score.ROOT, capture_output=True, text=True).stdout
            assert json.loads(out.splitlines()[-1])["hash"] == score.OUTPUT[Path(f).stem], (f, out)
    print("bench-strip-constructor-lb64-i9:", score.coop.registration_digest(plan), "dry run" if dry else "smoke")


if __name__ == "__main__":
    main(sys.argv[1:] == ["--dry"])
