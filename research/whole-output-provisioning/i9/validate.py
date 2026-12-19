#!/usr/bin/env python3
"""Dry run of bench-direct-prefault-i9, without timing (`just validate-bench-direct-prefault-i9`).

Checks the registration, the measure grid and the frozen child digest; plans every batch with
`ab validate`; runs the scorer's tests; then decodes the small random guard once per arm through
the real staged child and checks its bytes, its route field, its mpw_min_cap assignment, and
page telemetry. It does not check carry against the roles (`score.py --carry PIN` does that
before dispatch), because this dry run also runs on later master commits whose src has moved on.
"""

from __future__ import annotations

import hashlib
import json
import os
import subprocess
import sys

import score

SMOKE = "research/pooled-division/corpora/random.bz2"


def smoke(plan: dict) -> None:
    m = plan["measure"]
    out = score.ROOT / "target" / "direct-prefault-smoke.jsonl"
    out.unlink(missing_ok=True)
    argv = [
        m["ab"],
        "run",
        str(out),
        "--arms",
        ",".join(m["arms"]),
        "--threads",
        "4",
        "--rounds",
        "1",
        "--unpinned",
        SMOKE,
    ]
    subprocess.run(argv, cwd=score.ROOT, check=True)
    rows = [json.loads(line) for line in out.read_text().splitlines() if line.strip()]
    seen = set()
    for r in rows:
        short = score.arm_short(r["arm"])
        want_mpw = score.MPW_ARMS.get(short, 0)
        score.require(r.get("corpus") == "random", f"unexpected corpus {r.get('corpus')!r}")
        score.require(
            r.get("hash") == score.EXPECT_HASH["random"]
            and r.get("out") == score.EXPECT_BYTES["random"],
            f"wrong bytes on {short}",
        )
        score.require(
            r.get("glibc_tunables") == "",
            f"unexpected GLIBC_TUNABLES on {short}: {r.get('glibc_tunables')!r}",
        )
        score.require(
            r.get("mpw_min_cap") == want_mpw,
            f"wrong mpw_min_cap on {short}: {r.get('mpw_min_cap')!r} != {want_mpw!r}",
        )
        score.require(isinstance(r.get("used_direct"), bool), f"missing route on {short}")
        for key in (
            "user_s",
            "sys_s",
            "minflt",
            "majflt",
            "anon_huge_kib",
            "vm_hwm_kib",
            "vm_peak_kib",
        ):
            score.require(isinstance(r.get(key), (int, float)), f"missing {key} on {short}")
        seen.add(short)
    score.require(
        seen == {score.arm_short(a) for a in m["arms"]} and len(rows) == len(seen),
        f"smoke covered {sorted(seen)} in {len(rows)} rows",
    )
    print(f"staged child smoke: {len(rows)} arms byte-exact on random, mpw_min_cap verified")


def main() -> None:
    plan = json.loads(score.REG.read_bytes())
    score.coop.validate(plan)
    problems = score.cm.validate_measure(plan)
    score.require(not problems, f"invalid measure grid: {problems}")
    m = plan["measure"]
    for path, digest in m["builds"].items():
        score.require(
            hashlib.sha256((score.ROOT / path).read_bytes()).hexdigest() == digest,
            f"stale external executable {path}",
        )
    score.cm.prepare_batch(plan)
    for batch in range(plan["batches"]):
        rounds = score.cm.batch_rounds(plan, batch)
        subprocess.run(
            [
                m["ab"],
                "validate",
                "run",
                "target/direct-prefault-validation.jsonl",
                "--arms",
                ",".join(m["arms"]),
                "--threads",
                ",".join(map(str, m["threads"])),
                "--rounds",
                str(len(rounds)),
                "--round-start",
                str(rounds.start),
                *m["args"],
                *m["files"],
            ],
            cwd=score.ROOT,
            check=True,
        )
    env = dict(os.environ, PYTHONPATH=str(score.HERE))
    subprocess.run(
        [sys.executable, "-B", "-m", "unittest", str(score.HERE / "test_score.py")],
        cwd=score.ROOT,
        check=True,
        env=env,
    )
    smoke(plan)


if __name__ == "__main__":
    main()
