#!/usr/bin/env python3
"""Dry-run validator for `bench-atlas-stack-i9` (`just validate-bench-atlas-stack-i9`).

Verifies:
1. `bash -n run.sh` passes and `run.sh` satisfies `frontier/OPERATIONS.md` requirements.
2. `prediction.json` contains parents, non-Open statement, counter predictions, and frozen rule.
3. Unmodified `worker_stack_bench` compiles with `--features par-fused,atlas-stack` and
   `--features par-fused,worker-kernel-stack,atlas-stack` and passes SHA-256 exactness across
   `10t_par_fused`, `10t_par_fused_inmem`, and `1t_oneshot` on a synthetic multi-block stream.
4. `score.py` evaluates synthetic KEEP, HOLD, and STOP datasets correctly.
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
HARNESS = ROOT / "research/composition-probes/worker-kernel-stack/i9/harness/worker_stack_bench.rs"


def run(cmd: list[str], cwd: Path = ROOT, env: dict[str, str] | None = None) -> str:
    p = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit(
            f"command failed ({p.returncode}): {' '.join(cmd)}\nstdout:\n{p.stdout}\nstderr:\n{p.stderr}"
        )
    return p.stdout


def synth_rows(mult_def: float, mult_jcc: float, breadth_mult: float = 1.0) -> tuple[list[str], list[str], list[str]]:
    pf, br, t1 = [], [], []
    for b, m in (("default", mult_def), ("jcc32", mult_jcc)):
        for rd in range(6):
            for arm, f in (("pf_base", 1.10), ("pf_base_atlas", 1.10 * m), ("pf_wk", 1.00), ("pf_wk_atlas", m)):
                for cell in ("10t_par_fused", "10t_par_fused_inmem"):
                    pf.append(
                        json.dumps(
                            {
                                "build": b,
                                "corpus": "wikidata-x4",
                                "cell": cell,
                                "arm": arm,
                                "round": rd,
                                "order_pos": 0,
                                "out_bytes": 838800784,
                                "wall_s": 0.101 * f,
                                "cpu_s": 0.970 * f,
                                "rss_kb": 65000,
                            }
                        )
                    )
            for c in ("text", "runs", "pattern", "records", "random"):
                for arm, f in (("pf_wk", 1.00), ("pf_wk_atlas", breadth_mult)):
                    br.append(
                        json.dumps(
                            {
                                "build": b,
                                "corpus": c,
                                "cell": f"breadth_{c}",
                                "arm": arm,
                                "round": rd,
                                "order_pos": 0,
                                "out_bytes": 1000000,
                                "wall_s": 0.050 * f,
                                "cpu_s": 0.200 * f,
                                "rss_kb": 50000,
                            }
                        )
                    )
            for cell in ("1t_oneshot", "text_1t"):
                for arm, f in (("pf_wk", 1.00), ("pf_wk_atlas", 1.00)):
                    t1.append(
                        json.dumps(
                            {
                                "build": b,
                                "corpus": "text" if cell == "text_1t" else "wikidata-x1",
                                "cell": cell,
                                "arm": arm,
                                "round": rd,
                                "order_pos": 0,
                                "out_bytes": 1000000,
                                "wall_s": 0.050 * f,
                                "cpu_s": 0.050 * f,
                                "rss_kb": 20000,
                            }
                        )
                    )
    return pf, br, t1


def main() -> None:
    run_sh = HERE / "run.sh"
    run(["bash", "-n", str(run_sh)])
    src = run_sh.read_text()
    for token in (
        "exec 3>&1 4>&2",
        "exec 1>&3 2>&4",
        "bash bench/bundle.sh",
        "--locked",
        "git status --porcelain --untracked-files=no",
        "target/atlas-stack-i9",
    ):
        assert token in src, f"run.sh missing OPERATIONS.md token: {token}"

    pred = json.loads((HERE / "prediction.json").read_text())
    for key in ("parents", "non_open_behaviour", "arms", "predictions", "counter_predictions", "decision_rule"):
        assert key in pred, f"prediction.json missing {key}"
    assert "pf_wk" in pred["parents"] and "pf_base" in pred["parents"]
    assert "pf_wk_atlas_vs_pf_wk" in pred["counter_predictions"]

    # Smoke-build & exactness check with worker_stack_bench on synthetic multi-block stream.
    assert HARNESS.is_file(), f"missing harness: {HARNESS}"
    with tempfile.TemporaryDirectory(prefix="validate-atlas-stack-") as td:
        td_path = Path(td)
        wt = td_path / "wt"
        shutil.copytree(
            ROOT,
            wt,
            ignore=shutil.ignore_patterns(
                "target", "target-*", ".git", "corpora", "windows", "__pycache__"
            ),
        )
        shutil.copy2(HARNESS, wt / "examples/worker_stack_bench.rs")

        raw = bytearray()
        for i in range(6000):
            raw.extend(
                f'{{"id":"Q{i}","n":{i * 7 % 977},"s":"alpha beta gamma {i % 29}"}}\n'.encode()
            )
        raw.extend(b"Z" * 16_000)
        raw_bytes = bytes(raw)
        ref_sha = hashlib.sha256(raw_bytes).hexdigest()
        bz2_path = td_path / "smoke.bz2"
        p = subprocess.run(["bzip2", "-c", "-1"], input=raw_bytes, capture_output=True, check=True)
        bz2_path.write_bytes(p.stdout)

        td_target = ROOT / "target/validate-atlas-stack"
        env = dict(os.environ, CARGO_TARGET_DIR=str(td_target))
        for feats in ("par-fused,atlas-stack", "par-fused,worker-kernel-stack,atlas-stack"):
            run(
                [
                    "cargo",
                    "build",
                    "--release",
                    "--locked",
                    "--features",
                    feats,
                    "--example",
                    "worker_stack_bench",
                ],
                cwd=wt,
                env=env,
            )
            exe = td_target / "release/examples/worker_stack_bench"
            for mode, thr in (("10t_par_fused", "4"), ("10t_par_fused_inmem", "4"), ("1t_oneshot", "1")):
                out = run(
                    [
                        str(exe),
                        "--mode",
                        mode,
                        "--threads",
                        thr,
                        "--file",
                        str(bz2_path),
                        "--verify-sha",
                        "--expect-bytes",
                        str(len(raw_bytes)),
                        "--expect-sha",
                        ref_sha,
                    ],
                    cwd=wt,
                    env=env,
                )
                rec = json.loads(out)
                assert rec["sha256"] == ref_sha

        # Unit-test score.py on synthetic KEEP, HOLD, and STOP cases.
        for label, args, want in (
            ("keep", (0.965, 0.966, 1.000), "pf_wk_atlas: KEEP"),
            ("hold", (0.965, 0.995, 1.000), "pf_wk_atlas: HOLD"),
            ("stop_reg", (0.965, 0.966, 1.050), "pf_wk_atlas: STOP"),
            ("stop_nowin", (1.010, 1.020, 1.000), "pf_wk_atlas: STOP"),
        ):
            fake = td_path / f"score-{label}"
            fake.mkdir()
            pf, br, t1 = synth_rows(*args)
            (fake / "ab_par_fused.jsonl").write_text("\n".join(pf) + "\n")
            (fake / "ab_breadth.jsonl").write_text("\n".join(br) + "\n")
            (fake / "ab_1t.jsonl").write_text("\n".join(t1) + "\n")
            run([sys.executable, str(HERE / "score.py"), str(fake), "--prediction", str(HERE / "prediction.json")])
            outcome = (fake / "outcome.txt").read_text()
            assert want in outcome, f"{label}: got {outcome!r}, expected {want!r}"

    print("validate-bench-atlas-stack-i9: ALL PASS")


if __name__ == "__main__":
    main()
