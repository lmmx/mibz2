"""The registrations' dry checks, with no clock: `validate.py gap|lifecycle [--dry]`. Pinned files, plan
and scorer cases; with `--dry`, every build, `ab`'s validation of the exact batches and one round."""
import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

import arms
import plans
import score


def grid(plan, api, rss=lambda arm: 90_000):
    """A complete synthetic attempt; `api(arm, stem, threads, round)` is each run's seconds."""
    batches = []
    for i in range(plan["batches"]):
        samples = []
        for r, f, t, arm, k in score.measure.expected_cells(plan, score.measure.batch_rounds(plan, i)):
            stem, name = Path(f).stem, arm.split("@")[0]
            v = api(name, stem, t, r)
            samples.append(dict(round=r, file=f, threads=t, arm=arm, position=k, hash=score.OUTPUT[stem], cpu=1.0,
                                wall=1.0, read_s=0.02, api_s=v, last_byte_s=0.02 + v, rss_kb=rss(name), err="",
                                termination="success"))
        batches.append(dict(index=i, machine=dict.fromkeys(score.measure.ALWAYS_EQUAL, "i9"), samples=samples))
    return batches


def refuses(which, plan, whole):
    fn = score.SCORES[which]
    for key, bad in (("hash", "0" * 16), ("api_s", None), ("api_s", float("nan")), ("api_s", 2.0), ("rss_kb", 0),
                     ("position", 99), ("termination", "exit 1")):
        broken = copy.deepcopy(whole)
        # (the first arm but `history`, whose span is made from two others)
        sample = next(s for s in broken[1]["samples"] if not s["arm"].startswith("history"))
        sample[key] = bad
        try:
            fn(plan, broken)
        except ValueError:
            continue
        raise AssertionError(f"scored a run whose {key} is {bad}")
    for batches in (whole[:-1], [whole[0], *whole[:-1]], [{**b, "machine": {}} for b in whole]):
        try:
            fn(plan, batches)
        except ValueError:
            continue
        raise AssertionError("scored a partial grid, or one without its machine record")


def gap_cases(plan):
    ms = {"public": 0.3, "hash": 7.0, "fresh": 0.5, "core": -0.2}

    def api(arm, stem, threads, r):
        if arm == "history-idle":
            return 0.1082
        if arm == "history":
            return 0.1069 + 0.0007
        if arm == "clock":
            return 0.0945
        source, *levels = arm.split(".")
        v = {"rank-D": 94.8, "v38-D": 99.0, "stock-D": 97.0}[source] + sum(ms.get(x, 0) for x in levels)
        # an interaction: hashing costs 0.4 ms less in the public reader
        v -= 0.4 * ("hash" in levels and "public" in levels)
        return v / 1000 + 1e-5 * ((r * 7) % 5 - 2)

    whole = grid(plan, api)
    got = score.gap(plan, whole)
    parts = {k: round(v["ms"][0], 3) for k, v in got["parts_ms"].items()}
    assert parts == {"decoder source, at #3789's cell": 4.2, "api": 0.1, "consumer": 6.8, "state": 0.5, "cpus": -0.2,
                     "harness at History's end": 1.4, "harness at #3789's end": 0.3,
                     "starting from idle CPUs, at History's end": 0.6}, parts
    assert abs(got["measured_gap_ms"][0] - 13.7) < 1e-6 and got["reproduced"]
    assert abs(got["not_reproduced_ms"] + 0.122) < 1e-6
    far = score.gap(plan, grid(plan, lambda a, *x: 0.1 if a == "history-idle" else api(a, *x)))
    assert not far["reproduced"]
    refuses("gap", plan, whole)


def lifecycle_cases(plan):
    def run(want, ratios, noise=0.0, rss=lambda arm: 90_000):
        """`ratios`: {(stem, threads, sink, layout), None for any: cand over stock}."""
        def api(arm, stem, threads, r):
            build, _, sink, *_ = arm.split(".")
            kind, layout = build.split("-")
            v = 0.1
            if kind == "cand":
                for key, q in ratios.items():
                    if all(a in (None, b) for a, b in zip(key, (stem, threads, sink, layout))):
                        v *= q
                v *= 1 + noise * (1 if (r // score.CYCLE) % 2 else -1)
            return v
        got = score.lifecycle(plan, grid(plan, api, rss))
        assert got["verdict"] == want, (ratios, got["verdict"], got["faster"], got["losses"])
        return got

    good = {(None, None, None, None): 0.99}
    run("STOP", {})
    run("PASS", good)
    run("STOP", good, noise=0.1)
    # a gain on every corpus but Wikidata, or only at four threads, or only with the hash, is no gain
    run("STOP", {("text", None, None, None): 0.9, ("wikidata", 4, None, None): 0.9, (score.X4, None, "hash", None): 0.9})
    run("STOP", {**good, (None, 10, "ends", "J"): 1.02})
    assert run("PASS", {("wikidata", 10, "ends", None): 0.99})["faster"] == ["wikidata"]
    # any Wikidata loss, however small; elsewhere only one above 1.5%
    for cell in ((score.X4, 10, "ends"), (score.X4, 4, "ends"), (score.X4, 10, "hash"), ("wikidata", 4, "hash")):
        other = "wikidata" if cell[0] == score.X4 else score.X4
        run("LOSS", {(other, 10, "ends", None): 0.98, (*cell, None): 1.004})
    for stem in ("text", "runs", "pattern", "records", "random", "onebyte"):
        run("PASS", {(score.X4, 10, None, None): 0.98, (stem, 4, "ends", None): 1.01})
        run("LOSS", {(score.X4, 10, None, None): 0.98, (stem, 4, "ends", None): 1.02})
    run("LOSS", good, rss=lambda arm: 95_000 if arm.startswith("cand-J") else 90_000)
    # a tenth more of a small file's 7 MB is not a loss, nor 4% of a large one's 200 MB
    run("PASS", good, rss=lambda arm: 7_700 if arm.startswith("cand") else 7_000)
    run("PASS", good, rss=lambda arm: 208_000 if arm.startswith("cand") else 200_000)
    # noise that hides a loss is reported, as is a loss in one layout
    assert run("PASS", good)["unresolved"] == []
    got = run("PASS", {**good, ("onebyte", 4, "ends", "J"): 1.02})
    assert got["unresolved"] == ["onebyte 4T ends"], got["unresolved"]
    got = run("STOP", good, noise=0.1)
    assert len(got["unresolved"]) == 32, got["unresolved"]
    refuses("lifecycle", plan, grid(plan, lambda *_: 0.1))


def main(which, dry):
    path = score.PLANS[which]
    plan = json.loads(path.read_bytes())
    assert plan == getattr(plans, which)(), f"{path.name} is not what plans.py writes"
    score.coop.validate(plan)
    m = plan["measure"]
    problems = score.measure.validate_measure(plan)
    assert not problems, problems
    for name, want in {**plan["sources"], **m["builds"], **m["files"]}.items():
        file = score.ROOT / name
        if file != arms.WIKIDATA or file.is_file():
            assert hashlib.sha256(file.read_bytes()).hexdigest() == want, name
    assert (plan["batches"] * plan["rounds_per_batch"], len(m["arms"])) == {"gap": (46, 23), "lifecycle": (48, 6)}[which]
    {"gap": gap_cases, "lifecycle": lifecycle_cases}[which](plan)
    if dry:
        os.environ["CELL_DRY"] = "1"
        score.measure.prepare_batch(plan)
        threads = ",".join(map(str, m["threads"]))
        subprocess.run([m["ab"], "validate", "run", f"target/{path.stem}-dry.jsonl", "--arms", ",".join(m["arms"]),
                        "--threads", threads, "--round-start", "0", "--rounds", str(plan["rounds_per_batch"]),
                        *m["args"], *m["files"]], check=True, cwd=score.ROOT)
        # the pool every public arm gets on the i9, by its own source's dispatch: the decodes below
        # force one, so they cannot tell
        env = {k: v for k, v in os.environ.items() if k not in ("CELL_DRY", "CELL_WORKERS")}
        for arm in m["arms"]:
            name, child = arm.split("@")
            for t in m["threads"] if ".public." in name else []:
                got = subprocess.run([child, "dispatch", name, str(t)], check=True, cwd=score.ROOT, env=env,
                                     capture_output=True, text=True).stdout
                assert int(got) == t - 1, f"{name} at {t} threads: {got.strip()} pool workers on the i9"
        # every arm on every input once through the runner's child, against the registered output
        env = {**os.environ, "CELL_WORKERS": "9"}
        for f in m["files"]:
            stem = Path(f).stem
            if not arms.WIKIDATA.is_file() and stem.startswith("wikidata"):
                print(f"no corpora/wikidata.bz2: {stem} not decoded")
                continue
            for arm in m["arms"]:
                name, child = arm.split("@")
                out = subprocess.run([child, "child", name, "10", f], check=True, cwd=score.ROOT, env=env,
                                     capture_output=True, text=True).stdout
                got = json.loads(out.splitlines()[-1])
                assert got["hash"] == score.OUTPUT[stem], (arm, f, out)
                # what verify_grid and the scorer refuse only after the machine time is spent
                assert got["wall"] > 0 and got["cpu"] > 0 and got["rss_kb"] > 0 and not got["err"], (arm, f, out)
                assert got.get("api_s", 1) > 0 and (name.startswith("history") or got["api_s"]), (arm, f, out)
    print(f"{path.stem}: {score.coop.registration_digest(plan)} {'dry run' if dry else 'smoke'}")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:] == ["--dry"])
