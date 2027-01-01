"""Dry validation of bench-sparse-open-stream-i9, without a clock: pinned files, the plan's schema and
the frozen scorer on synthetic grids (wall, last byte, peak RSS, tampered samples). With `--dry`, also
the four binaries built from the exact pinned commits, `ab validate run` on the exact batch, and a
real decode of every input by every arm at both thread counts.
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
NAMES = list(score.ARMS)


def grid(plan, wall_fn, last_fn=None):
    """A complete synthetic attempt across 10T and 2T."""
    batches = []
    for i in range(plan["batches"]):
        samples = []
        for r, f, t, arm, k in score.measure.expected_cells(
            plan, score.measure.batch_rounds(plan, i)
        ):
            stem = Path(f).stem
            arm_name = arm.split("@")[0]
            w = wall_fn(arm_name, stem, t, r)
            lb = last_fn(arm_name, stem, t, r, w) if last_fn else w * 0.98
            samples.append(
                dict(
                    round=r,
                    file=f,
                    threads=t,
                    arm=arm,
                    position=k,
                    hash=score.OUTPUT[stem],
                    cpu=w * (8.2 if t == 10 else 1.9),
                    wall=w,
                    last_byte_s=lb,
                    rss_kb=36_000,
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
    def run(want, ratios, noise=0.0, last_fn=None):
        def wall_fn(arm, stem, t, r):
            v = 0.0392 if (stem == score.PRIMARY and t == 10) else 0.050
            if arm.startswith("cand-"):
                layout = arm.split("-")[-1]
                for (s, th, x), q in ratios.items():
                    if s in (None, stem) and th in (None, t) and x in (None, layout):
                        v *= q
            swing = (1 if arm.startswith("cand-") else 0) * (1 if (r // score.CYCLE) % 2 else -1)
            return v * (1 + noise * swing)

        got = score.score(plan, grid(plan, wall_fn, last_fn=last_fn))
        assert got["verdict"] == want, (ratios, got)
        return got

    strong = {
        (None, 10, None): 0.95,
        (score.PRIMARY, 10, None): 0.75,
        ("wikidata-x4", 10, None): 0.75,
    }
    run("STOP", {})
    res = run("PASS", strong)
    assert not res["reached_8gbs"], res
    res8 = run("PASS", {**strong, (score.PRIMARY, 10, None): 0.65})
    assert res8["reached_8gbs"], res8
    run("STOP", {(None, 10, None): 0.90}, noise=0.35)
    run("STOP", {**strong, (score.PRIMARY, 10, "J"): 1.60})
    run("STOP", {**strong, (score.PRIMARY, 10, "D"): 1.60})
    run("LOSS", {**strong, ("wikidata-x4", 10, None): 1.15})

    # Secondary guards at 10T (proportionate trade-off + material loss)
    for stem in score.OTHER_GUARDS:
        r1 = run("PASS", {**strong, (stem, 10, None): 1.025 / 0.95})
        assert not r1["proportionate_notes"], r1
        keep_text_lb = (
            (lambda arm, s, t, _r, w: 0.049 if (s == "text" and t == 10) else w * 0.98)
            if stem == "text"
            else None
        )
        r2 = run("PASS", {**strong, (stem, 10, None): 1.040 / 0.95}, last_fn=keep_text_lb)
        assert any(stem in n for n in r2["proportionate_notes"]), r2
        run("LOSS", {**strong, (stem, 10, None): 1.065 / 0.95})

    # A loss at 2T must trigger LOSS even when 10T wins cleanly
    for stem in score.OTHER_GUARDS:
        res_2t = run("LOSS", {**strong, (stem, 2, None): 1.05})
        assert f"{stem}@2T" in res_2t["material_secondary_losses"], res_2t
        run("PASS", {**strong, (stem, 2, None): 1.025})

    # A Wikidata loss beyond noise at 2T is the owner's to accept: STOP, never PASS
    for stem in (score.PRIMARY, *score.WIKIDATA_GUARDS):
        for q in (1.01, 1.10):
            res_2t = run("STOP", {**strong, (stem, 2, None): q})
            assert [x.split()[0] for x in res_2t["owner_reserved"]] == [f"{stem}@2T"], res_2t
        run("LOSS", {**strong, (stem, 2, None): 1.10, ("runs", 10, None): 1.20})
    assert not res["owner_reserved"], res
    # the same size of loss inside the noise is not one
    assert not run("PASS", {**strong, (score.PRIMARY, 2, None): 1.01}, noise=0.05)["owner_reserved"]

    # Explicit text@10T last-byte regression must trigger LOSS even when text wall wins!
    def bad_text_last(arm, stem, t, _r, w):
        if stem == "text" and t == 10:
            return w * (0.99 if arm.startswith("cand-") else 0.80)
        return w * 0.98

    res_tl = run("LOSS", strong, last_fn=bad_text_last)
    assert "text@10T-last_byte" in res_tl["material_secondary_losses"], res_tl

    # Peak RSS: the same fast grid, one cell's candidate memory changed (MiB, against stock's)
    whole = grid(plan, lambda arm, stem, t, r: 0.0392 if not arm.startswith("cand-") else 0.029)
    level = grid(plan, lambda arm, stem, t, r: 0.0392 if not arm.startswith("cand-") else 0.038)

    def rss(want, base, growth, stock=36.0, rounds=None):
        got = copy.deepcopy(base)
        for b in got:
            for s in b["samples"]:
                cell = (Path(s["file"]).stem, s["threads"])
                if cell in growth:
                    hit = s["arm"].startswith("cand-") and (rounds is None or s["round"] in rounds)
                    s["rss_kb"] = round(1024 * (stock + (growth[cell] if hit else 0)))
        res = score.score(plan, got)
        assert res["verdict"] == want, (growth, stock, res)
        return res

    for stem in score.OUTPUT:
        for t in score.THREADS:
            if (stem, t) == ("wikidata-x4", t):
                continue
            assert not rss("PASS", whole, {(stem, t): 3.5})["proportionate_notes"]
            assert rss("PASS", whole, {(stem, t): 14.0})["proportionate_notes"]
            assert rss("PASS", whole, {(stem, t): 63.0})["proportionate_notes"]
            assert rss("LOSS", whole, {(stem, t): 65.0})["material_memory_losses"]
            # one round's spike in one layout is enough: the maxima are judged too
            assert rss("LOSS", whole, {(stem, t): 65.0}, rounds={7})["material_memory_losses"]
            # a 3% gain does not pay for 14 MiB, as StreamPool v2's did not
            assert rss("LOSS", level, {(stem, t): 14.0})["material_memory_losses"]
            rss("PASS", level, {(stem, t): 3.5})
    for t in score.THREADS:
        x1, x4 = (score.PRIMARY, t), ("wikidata-x4", t)
        rss("PASS", whole, {x1: 9.0, x4: 40.0})
        rss("LOSS", whole, {x1: 9.0, x4: 42.0})
        # growth with the input's length is refused even below 10%
        rss("LOSS", whole, {x4: 33.0}, stock=400.0)
        rss("LOSS", whole, {x1: -20.0, x4: 33.0}, stock=400.0)

    # Malformed / tampered samples raise ValueError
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

    # Dropping last_byte_s on text@10T must raise ValueError (no silent wall fallback).
    missing_lb = copy.deepcopy(whole)
    for b in missing_lb:
        for s in b["samples"]:
            if Path(s["file"]).stem == "text" and s["threads"] == 10 and s["arm"].startswith("cand-"):
                s["last_byte_s"] = None
    try:
        score.score(plan, missing_lb)
    except ValueError:
        pass
    else:
        raise AssertionError("scored text@10T with missing last_byte_s")

    # Valid ab rounding (wall rounded to 100us: 0.0040 vs last_byte_s to 1us: 0.004020) must pass.
    rounded = copy.deepcopy(whole)
    rounded[0]["samples"][0]["wall"] = 0.0040
    rounded[0]["samples"][0]["last_byte_s"] = 0.004020
    score.score(plan, rounded)

    blank = [{**b, "machine": {}} for b in whole]
    for batches in (whole[:1], [whole[0], whole[0]], blank):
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
    assert plan["roles"] == {"baseline": arms.STOCK, "candidate": arms.CAND}
    for name, (_, want) in arms.INPUTS.items():
        assert score.OUTPUT[name] == want, name
    assert set(arms.INPUTS) == set(score.OUTPUT) == {Path(f).stem for f in m["files"]}
    assert [a.split("@")[0] for a in m["arms"]] == NAMES
    assert len({a.split("@")[1] for a in m["arms"]}) == 1 and m["threads"] == list(score.THREADS)
    assert plan["batches"] * plan["rounds_per_batch"] == score.CYCLES * score.CYCLE
    cases(plan)
    if dry:
        score.measure.prepare_batch(plan)
        subprocess.run(
            [
                m["ab"],
                "validate",
                "run",
                "target/sparse-open-stream-dry.jsonl",
                "--arms",
                ",".join(m["arms"]),
                "--threads",
                ",".join(str(t) for t in m["threads"]),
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
        child = m["arms"][0].split("@")[1]
        for arm_name in NAMES:
            for t in ("10", "2"):
                for f in m["files"]:
                    stem = Path(f).stem
                    if not (score.ROOT / CORPUS).is_file() and stem in ("wikidata", "wikidata-x4"):
                        continue
                    out = subprocess.check_output(
                        [child, "child", arm_name, t, f],
                        cwd=score.ROOT,
                        text=True,
                    ).strip()
                    rec = json.loads(out.splitlines()[-1])
                    assert rec["hash"] == score.OUTPUT[stem], (arm_name, t, f, rec)
                    assert rec["err"] == "" and rec["wall"] > 0 and rec["cpu"] > 0, (arm_name, t, f, rec)
        print(
            "bench-sparse-open-stream-i9:",
            score.coop.registration_digest(plan),
            "dry run OK",
        )
    else:
        print(
            "bench-sparse-open-stream-i9:",
            score.coop.registration_digest(plan),
            "smoke OK",
        )


if __name__ == "__main__":
    main(sys.argv[1:] == ["--dry"])
