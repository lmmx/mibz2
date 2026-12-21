"""Dry-run and live quiet-gate validator for bench-factorial-v5-i9."""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = ROOT / "bench/cooperative/bench-factorial-v5-i9.json"
CHILD = HERE / "child.sh"
SCORE = HERE / "score.py"

sys.path.insert(0, str(ROOT / "bench"))
import coop_measure as measure  # noqa: E402
import cooperative as coop  # noqa: E402


def sha256_file(path: Path) -> str:
    """Return lowercase hex SHA-256 of a file."""
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    """Validate schema, digests, scorer self-test, 32 dry arms, and live ab run quiet gate."""
    subprocess.run(["bash", "-n", str(CHILD)], check=True)
    assert os.access(CHILD, os.X_OK), f"{CHILD} is not executable"

    plan = json.loads(PLAN.read_text())
    coop.validate(plan)
    errs = measure.validate_measure(plan)
    assert not errs, f"measure validation errors: {errs}"

    has_corpora = (ROOT / "corpora/wikidata.bz2").is_file()
    for section, mapping in (
        ("sources", plan.get("sources", {})),
        ("measure.builds", plan["measure"].get("builds", {})),
    ):
        for rel, want in mapping.items():
            p = ROOT / rel
            assert p.is_file(), f"missing {section} file: {rel}"
            got = sha256_file(p)
            assert got == want, f"SHA-256 mismatch for {rel}: got {got} != want {want}"
    if has_corpora:
        for rel, want in plan["measure"].get("files", {}).items():
            p = ROOT / rel
            assert p.is_file(), f"missing measure.files file: {rel}"
            got = sha256_file(p)
            assert got == want, f"SHA-256 mismatch for {rel}: got {got} != want {want}"

    pred = json.loads((HERE / "prediction.json").read_text())
    want_arms = [
        f"{pfx}_{a['name']}@research/composition-probes/factorial-stack-composition/v5/child.sh"
        for pfx in ("d", "j")
        for a in pred["arms"]
    ]
    assert plan["measure"]["arms"] == want_arms, "plan arms diverge from prediction.json"

    subprocess.run([sys.executable, "-B", str(SCORE), "--self-test"], check=True)

    dry_env = os.environ.copy()
    dry_env["FACTORIAL_V5_DRY"] = "1"
    for entry in plan["measure"]["arms"]:
        arm = entry.split("@", 1)[0]
        out = subprocess.check_output(
            [str(CHILD), "validate", "--arms", arm],
            cwd=str(ROOT),
            env=dry_env,
            text=True,
        ).strip()
        assert out == "ab validate/1 parallel", f"unexpected validate output for {arm}: {out!r}"

    if not has_corpora:
        print(
            "validate-bench-factorial-v5-i9: PASS (32 dry arms; external corpora absent on CI runner)"
        )
        return 0

    # Ensure ab binary is built for the live quiet-gate test.
    ab = ROOT / "target/release/examples/ab"
    if not ab.is_file():
        subprocess.run(
            ["cargo", "build", "--release", "--example", "ab", "--locked"],
            cwd=str(ROOT),
            check=True,
        )

    real_env = os.environ.copy()
    real_env.pop("FACTORIAL_V5_DRY", None)
    for arm in ("d_arm00_BASE", "j_arm15_RBSM"):
        out = subprocess.check_output(
            [str(CHILD), "validate", "--arms", arm],
            cwd=str(ROOT),
            env=real_env,
            text=True,
        ).strip()
        assert out == "ab validate/1 parallel", f"real validate failed for {arm}: {out!r}"

    with tempfile.TemporaryDirectory(prefix="factorial-v5-val-") as td:
        jsonl = Path(td) / "smoke.jsonl"
        arm_spec = (
            "d_arm00_BASE@research/composition-probes/factorial-stack-composition/v5/child.sh,"
            "j_arm15_RBSM@research/composition-probes/factorial-stack-composition/v5/child.sh"
        )
        t0 = time.monotonic()
        subprocess.run(
            [
                str(ab),
                "run",
                str(jsonl),
                "--arms",
                arm_spec,
                "--threads",
                "1,10",
                "--rounds",
                "2",
                "--settle",
                "0",
                "--unpinned",
                "corpora/wikidata.bz2",
            ],
            cwd=str(ROOT),
            env=real_env,
            check=True,
        )
        elapsed = time.monotonic() - t0
        recs = [json.loads(line) for line in jsonl.read_text().splitlines() if line.strip()]
        assert len(recs) == 8, f"expected 8 records, got {len(recs)}"
        hashes = set()
        for idx, rec in enumerate(recs):
            assert rec["termination"] == "success" and not rec.get("err"), rec
            want_out = 209_700_196 if rec["threads"] == 1 else 838_800_784
            assert rec["out"] == want_out, rec
            assert rec["wall"] > 0 and rec["cpu"] > 0 and rec["rss_kb"] > 0, rec
            hashes.add(rec["hash"])
            if idx >= 1:
                gate = rec.get("gate", {})
                assert gate.get("kind") == "window", f"unexpected gate sample at idx={idx}: {gate}"
                assert rec["others_busy"] < 0.50, f"high others_busy at idx={idx}: {rec['others_busy']}"
        assert hashes == {"a8830caee5c511a6"}, hashes
        print(
            f"validate-bench-factorial-v5-i9: PASS (32 dry arms + 2 real builds + live ab run "
            f"8 cells in {elapsed:.2f}s, 0 gate misfires after run 0)"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
