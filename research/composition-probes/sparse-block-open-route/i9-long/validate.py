"""Dry validation of bench-sparse-open-long-i9, without a clock: pinned files, the plan and the frozen
scorer on synthetic grids. With `--dry`, also the two binaries, `ab validate run` on the exact
batch, and one decode of every input by every arm, whose paused arms must take longer than their
pauses add up to."""

import copy
import hashlib
import json
from pathlib import Path
import subprocess
import sys

import arms
import score

OTHER = {}  # the other length of each kind
for _k, (_a, _b) in score.LENGTHS.items():
    OTHER[f"{_k}-x{_a}"], OTHER[f"{_k}-x{_b}"] = f"{_k}-x{_b}", f"{_k}-x{_a}"


def grid(plan, wall={}, cpu={}, rss={}, noise=0.0, only=None):
    """A synthetic attempt: `wall` and `cpu` scale the candidate by file; `rss` adds MiB to it, by
    (file, paused), in round `only` if given."""
    batches = []
    for i in range(plan["batches"]):
        samples = []
        for r, f, t, arm, k in score.measure.expected_cells(plan, score.measure.batch_rounds(plan, i)):
            stem, name = Path(f).stem, arm.split("@")[0]
            cand, swing = name.startswith("cand"), 1 if (r // score.CYCLE) % 2 else -1
            more = rss.get((stem, "pause" in name), 0) if cand and only in (None, r) else 0
            samples.append(
                dict(
                    round=r, file=f, threads=t, arm=arm, position=k, hash=score.OUTPUT[stem], err="",
                    termination="success",
                    wall=0.5 * (wall.get(stem, 0.9) * (1 + noise * swing) if cand else 1),
                    cpu=2.0 * (cpu.get(stem, 1.0) if cand else 1),
                    rss_kb=round(1024 * (100 + more)),
                )
            )
        batches.append(dict(index=i, machine=dict.fromkeys(score.measure.ALWAYS_EQUAL, "i9"), samples=samples))
    return batches


def cases(plan):
    def run(want, named=None, **kw):
        got = score.score(plan, grid(plan, **kw))
        assert got["verdict"] == want, (kw, got["verdict"], got["losses"], got["costs_for_the_owner"])
        if named:
            assert any(named in x for x in got["losses"] + got["costs_for_the_owner"]), (named, got)
        return got

    run("CLEAR")
    for s in score.OUTPUT:
        primary = s == score.PRIMARY or s.startswith("text")
        run("LOSS", f"{s} wall", wall={s: 1.02} if primary else {s: 1.04})
        if not primary:
            run("CLEAR", wall={s: 1.02})
        run("COSTS" if s == score.PRIMARY else "CLEAR", wall={s: 1.02}, noise=0.05)
        # section 2d: 10% less wall clearly pays for 5% more CPU, and not for 8% or 12%
        run("CLEAR", cpu={s: 1.05})
        run("COSTS", f"{s} CPU", cpu={s: 1.08})
        run("COSTS", f"{s} CPU", cpu={s: 1.12})
        both = lambda p, mib: {(s, p): mib, (OTHER.get(s, s), p): mib}
        for p in (False, True):
            run("CLEAR", rss=both(p, 63))
            run("COSTS", "peak RSS", rss=both(p, 65))
            run("LOSS", "not 5% faster", wall={s: 0.97}, rss=both(p, 65))
            run("LOSS", "above 160", rss=both(p, 161))
        # one round's spike is enough, in any round that arm has
        run("COSTS", "peak RSS", rss=both(False, 65), only=30)
        run("COSTS", "peak RSS", rss=both(True, 65), only=3)
    for k, (a, b) in score.LENGTHS.items():
        for p in (False, True):
            most = score.RSS_LENGTH_MIB[k]
            run("LOSS", f"from x{a} to x{b}", rss={(f"{k}-x{b}", p): most + 1})
            run("LOSS", f"from x{a} to x{b}", rss={(f"{k}-x{b}", p): most + 1, (f"{k}-x{a}", p): -20})
            run("CLEAR", rss={(f"{k}-x{b}", p): most - 1})
            run("COSTS", rss={(f"{k}-x{b}", p): 100, (f"{k}-x{a}", p): 101 - most})
    run("COSTS", "not 5% faster", wall={score.PRIMARY: 0.97})

    whole = grid(plan)
    for key, bad in (
        ("hash", "0" * 16), ("wall", None), ("wall", 0.0), ("wall", float("nan")), ("cpu", 0.0),
        ("rss_kb", 0), ("position", 99), ("termination", "exit 1"), ("err", "x"),
    ):
        broken = copy.deepcopy(whole)
        broken[1]["samples"][5][key] = bad
        try:
            score.score(plan, broken)
        except ValueError:
            continue
        raise AssertionError(f"scored a run whose {key} is {bad}")
    for batches in (whole[:1], [whole[0]] * 4, [{**b, "machine": {}} for b in whole]):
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
        got = hashlib.sha256((score.ROOT / path).read_bytes()).hexdigest()
        assert got == want, f"{path} is {got}, expected {want}"
    assert plan["roles"] == {"baseline": arms.STOCK, "candidate": arms.CAND}
    assert {k: v[3] for k, v in arms.INPUTS.items()} == score.OUTPUT
    assert [Path(f).stem for f in m["files"]] == list(score.OUTPUT)
    assert [a.split("@")[0] for a in m["arms"]] == list(score.ARMS) and m["threads"] == list(score.THREADS)
    assert plan["batches"] * plan["rounds_per_batch"] == score.CYCLES * score.CYCLE
    caps = score.measure._caps(m["args"])
    assert caps == {a: score.PAUSED_ROUNDS for a in m["arms"] if "-pause-" in a}, caps
    cases(plan)
    if dry:
        score.measure.prepare_batch(plan)
        subprocess.run(
            [
                m["ab"], "validate", "run", "target/sparse-open-long-dry.jsonl",
                "--arms", ",".join(m["arms"]), "--threads", ",".join(map(str, m["threads"])),
                "--round-start", "0", "--rounds", str(plan["rounds_per_batch"]), *m["args"], *m["files"],
            ],
            check=True,
            cwd=score.ROOT,
        )
        for f in m["files"]:
            stem = Path(f).stem
            if arms.made(stem, score.ROOT / "target/sparse-open-long-i9") is None:
                continue
            for arm in m["arms"]:
                name, child = arm.split("@")
                out = subprocess.check_output([child, "child", name, "10", f], cwd=score.ROOT, text=True)
                rec = json.loads(out.strip().splitlines()[-1])
                assert rec["hash"] == score.OUTPUT[stem] and not rec["err"], (arm, f, rec)
                # (a read returns a block at most, and a block is at most 46 MiB of output)
                least = 0.003 * (rec["out"] // (46 << 20)) if "-pause-" in name else 0
                assert rec["wall"] > least and rec["cpu"] > 0 and rec["rss_kb"] > 0, (arm, f, rec)
    print("bench-sparse-open-long-i9:", score.coop.registration_digest(plan), "dry run OK" if dry else "smoke OK")


if __name__ == "__main__":
    main(sys.argv[1:] == ["--dry"])
