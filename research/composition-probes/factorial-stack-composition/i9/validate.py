"""Dry-run validator for bench-factorial-stack-i9.

Checks:
  1. bash -n on child.sh
  2. Cooperative schema-2 plan validation + exact SHA-256 verification of files, sources, builds
  3. score.py --self-test (Yates orthogonality, synthetic recovery, H33 rule, #3822 guardrail, bad hash)
  4. All 32 arm names accepted by child.sh validate --arms (FACTORIAL_STACK_DRY=1)
  5. Real cargo build + #3820 asm_check.py + clock.rs smoke execution on d_arm00_BASE and j_arm15_RBSMXP
     at 1T and 10T on corpora/wikidata.bz2 (exercises real build + timing + verification path)
"""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = ROOT / "bench/cooperative/bench-factorial-stack-i9.json"
CHILD = HERE / "child.sh"
SCORE = HERE / "score.py"

sys.path.insert(0, str(ROOT / "bench"))
import coop_measure as measure  # noqa: E402
import cooperative as coop  # noqa: E402


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    # 1. Shell syntax check.
    subprocess.run(["bash", "-n", str(CHILD)], check=True)
    assert os.access(CHILD, os.X_OK), f"{CHILD} is not executable"

    # 2. Schema-2 plan & digest validation.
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

    # Verify all 32 arms match prediction.json.
    pred = json.loads((HERE / "prediction.json").read_text())
    want_arms = [
        f"{pfx}_{a['name']}@research/composition-probes/factorial-stack-composition/i9/child.sh"
        for pfx in ("d", "j")
        for a in pred["arms"]
    ]
    assert plan["measure"]["arms"] == want_arms, "plan arms diverge from prediction.json"

    # 3. Scorer unit self-test.
    subprocess.run([sys.executable, "-B", str(SCORE), "--self-test"], check=True)

    # 4. Fast dry-run check of all 32 arm names through child.sh.
    dry_env = os.environ.copy()
    dry_env["FACTORIAL_STACK_DRY"] = "1"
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
            "validate-bench-factorial-stack-i9: PASS (32 dry arms; external corpora absent on CI runner)"
        )
        return 0

    # 5. Real compile + #3820 asm_check + real execution smoke test on endpoints (arm00 default, arm15 jcc32).
    real_env = os.environ.copy()
    real_env.pop("FACTORIAL_STACK_DRY", None)
    for arm in ("d_arm00_BASE", "j_arm15_RBSMXP"):
        out = subprocess.check_output(
            [str(CHILD), "validate", "--arms", arm],
            cwd=str(ROOT),
            env=real_env,
            text=True,
        ).strip()
        assert out == "ab validate/1 parallel", f"real validate failed for {arm}: {out!r}"
        for t in ("1", "10"):
            raw = subprocess.check_output(
                [str(CHILD), "child", arm, t, str(ROOT / "corpora/wikidata.bz2")],
                cwd=str(ROOT),
                env=real_env,
                text=True,
            ).strip()
            rec = json.loads(raw)
            assert rec["out"] == 209_700_196, f"{arm}/{t}T out={rec['out']}"
            assert rec["wall"] > 0 and rec["cpu"] > 0 and rec["rss_kb"] > 0, rec
            assert isinstance(rec["hash"], str) and "-" in rec["hash"], rec

    # Also exercise the materialized wikidata-x4.concat path end-to-end.
    raw_x4 = subprocess.check_output(
        [str(CHILD), "child", "d_arm00_BASE", "10", str(HERE / "wikidata-x4.concat")],
        cwd=str(ROOT),
        env=real_env,
        text=True,
    ).strip()
    rec_x4 = json.loads(raw_x4)
    assert rec_x4["out"] == 838_800_784, f"d_arm00_BASE/x4/10T out={rec_x4['out']}"
    assert rec_x4["hash"] == "8ce2b0adf3117fb8-0000000000042fc4", rec_x4
    assert rec_x4["wall"] > 0 and rec_x4["cpu"] > 0 and rec_x4["rss_kb"] > 0, rec_x4

    print("validate-bench-factorial-stack-i9: PASS (32 dry arms + 2 real builds + 5 timed smoke runs)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
