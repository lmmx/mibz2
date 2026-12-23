"""Validate all three compiled children against the registered grid and end-to-end scorer, without timing."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

import score


def _smoke_test_compiled_children(plan: dict) -> None:
    """Run one real compiled invocation per arm on repo-tracked text.bz2 and random.bz2
    (without invoking x4-only check-project-x4) and verify actual JSON output through score.py."""
    m = plan["measure"]
    pin = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=score.ROOT, text=True).strip()
    rustc_vv = subprocess.check_output(["rustc", "-vV"], cwd=score.ROOT, text=True).rstrip("\n")
    stamp_in = f"{pin}\n{rustc_vv}\n{os.environ.get('RUSTFLAGS', '')}\n{os.environ.get('CARGO_ENCODED_RUSTFLAGS', '')}\n"
    stamp = hashlib.sha256(stamp_in.encode()).hexdigest()
    cache = score.ROOT / "target" / f"project-qual-{stamp}"
    smoke_out = score.ROOT / "target" / "project-qual-smoke.jsonl"
    if smoke_out.exists():
        smoke_out.unlink()

    arm_bins = {
        "stock": cache / "stock-child",
        "prod3491": cache / "prod3491-child",
        "carried": cache / "project-child",
        "lifetime": cache / "project-child",
        "project": cache / "project-child",
    }
    smoke_files = [
        "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
        "research/pooled-division/corpora/random.bz2",
    ]
    arm_args = [f"{arm}@{arm_bins[arm]}" for arm in score.ARMS]
    argv = [
        m["ab"],
        "run",
        str(smoke_out),
        "--arms",
        ",".join(arm_args),
        "--threads",
        "10",
        "--rounds",
        "1",
        "--unpinned",
        *smoke_files,
    ]
    subprocess.run(argv, cwd=score.ROOT, check=True)
    raw_records = [json.loads(line) for line in smoke_out.read_text().splitlines() if line.strip()]
    expected = len(score.ARMS) * len(smoke_files)
    if len(raw_records) != expected:
        raise ValueError(f"smoke run produced {len(raw_records)} samples, expected {expected}")
    stems_to_file = {Path(f).stem: f for f in smoke_files}
    seen = set()
    for pos, rec in enumerate(raw_records):
        corpus = rec.get("corpus")
        if corpus not in stems_to_file:
            raise ValueError(f"unexpected corpus {corpus!r}")
        cell = (rec.get("round"), stems_to_file[corpus], rec.get("threads"), rec.get("arm"), pos)
        norm = score.cm.sample_of(rec, cell)
        stem = score.validate_sample_fields(norm)
        arm = norm["arm"].split("@")[0]
        seen.add((stem, arm))
    if len(seen) != expected:
        raise ValueError(f"smoke run missing (stem, arm) pairs: got {len(seen)}/{expected}")
    print(f"End-to-end compiled scorer smoke PASS: {len(raw_records)}/{expected} real samples verified")


def main() -> None:
    plan = json.loads(score.REG.read_bytes())
    score.coop.validate(plan)
    problems = score.cm.validate_measure(plan)
    if problems:
        raise ValueError(problems)
    m = plan["measure"]
    for path, digest in m["builds"].items():
        if hashlib.sha256((score.ROOT / path).read_bytes()).hexdigest() != digest:
            raise ValueError(f"stale external executable {path}")
    score.cm.prepare_batch(plan)
    for batch in range(plan["batches"]):
        rounds = score.cm.batch_rounds(plan, batch)
        argv = [
            m["ab"],
            "validate",
            "run",
            "target/project-qual-validation.jsonl",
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
        ]
        subprocess.run(argv, cwd=score.ROOT, check=True)
    env = dict(os.environ)
    env["PYTHONPATH"] = str(score.HERE)
    subprocess.run(
        [sys.executable, "-B", "-m", "unittest", str(score.HERE / "test_score.py")],
        cwd=score.ROOT,
        check=True,
        env=env,
    )
    _smoke_test_compiled_children(plan)


if __name__ == "__main__":
    main()
