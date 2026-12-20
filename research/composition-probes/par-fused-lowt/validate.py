#!/usr/bin/env python3
"""Dry-run validator for bench-par-fused-lowt-i9 (invoked by `just validate-bench-par-fused-lowt-i9`).

Verifies:
1. score_lowt.py unit tests pass.
2. run.sh syntax passes `bash -n`.
3. Harness compiles cleanly with `--features par-fused`.
4. Deterministic malformed-input parity suite passes on text, runs, pattern at 1,2,3,4,5 total cores.
5. Exact SHA-256 + peak OS thread capture + 2-round mini smoke across text, runs, pattern at
   1c_1t, all_2t (strict + spare), 4c_4t, and all_4t (strict + spare), scored via score_lowt.py.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CORPUS_DIR = ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora"


def run(
    cmd: list[str], cwd: Path = ROOT, env: dict[str, str] | None = None
) -> subprocess.CompletedProcess[str]:
    """Run a subprocess command and exit with diagnostics on non-zero return."""
    r = subprocess.run(cmd, cwd=cwd, env=env, capture_output=True, text=True)
    if r.returncode != 0:
        print(f"COMMAND FAILED ({r.returncode}): {' '.join(cmd)}", file=sys.stderr)
        if r.stdout:
            print("STDOUT:\n" + r.stdout, file=sys.stderr)
        if r.stderr:
            print("STDERR:\n" + r.stderr, file=sys.stderr)
        sys.exit(r.returncode)
    return r


def main() -> int:
    """Execute the full dry-run validation sequence for bench-par-fused-lowt-i9."""
    print("[1/5] Running score_lowt.py unit tests...")
    run([sys.executable, str(HERE / "test_score_lowt.py")])

    print("[2/5] Checking run.sh syntax...")
    run(["bash", "-n", str(HERE / "run.sh")])

    with tempfile.TemporaryDirectory(prefix="validate-par-fused-lowt-") as tmp:
        td = Path(tmp)
        ex_dst = ROOT / "examples/par_fused_lowt_bench.rs"
        ex_src = HERE / "harness/par_fused_lowt_bench.rs"
        existed = ex_dst.exists()
        shutil.copy2(ex_src, ex_dst)
        try:
            print("[3/5] Building par_fused_lowt_bench harness (--features par-fused)...")
            bin_td = td / "target-head"
            env = dict(os.environ)
            env.pop("RUSTFLAGS", None)
            run(
                [
                    "cargo",
                    "build",
                    "--quiet",
                    "--release",
                    "--features",
                    "par-fused",
                    "--example",
                    "par_fused_lowt_bench",
                    "--target-dir",
                    str(bin_td),
                ],
                env=env,
            )
            bin_path = bin_td / "release/examples/par_fused_lowt_bench"

            corpora = {
                "text": CORPUS_DIR / "text.bz2",
                "runs": CORPUS_DIR / "runs.bz2",
                "pattern": CORPUS_DIR / "pattern.bz2",
            }
            files_csv = ",".join(str(p) for p in corpora.values())

            print(
                "[4/5] Running malformed-input parity suite across text, runs, pattern at 1,2,3,4,5 cores..."
            )
            mres = run(
                [
                    str(bin_path),
                    "--malformed-suite",
                    "--files",
                    files_csv,
                    "--threads",
                    "1,2,3,4,5",
                ]
            )
            mrec = json.loads(mres.stdout.strip())
            mrec["build"] = "default"
            assert mrec["passed"] and mrec["mismatches"] == 0, f"malformed parity failed: {mrec}"
            print(
                f"  malformed suite OK: {mrec['cases']} cases, {mrec['total_checks']} checks, 0 mismatches"
            )

            print(
                "[5/5] Running exactness, thread-count capture & 2-round mini smoke (1c_1t, all_2t, 4c_4t, all_4t)..."
            )
            run_dir = td / "smoke-run"
            run_dir.mkdir()
            (run_dir / "malformed_parity.jsonl").write_text(
                json.dumps(mrec) + "\n", encoding="utf-8"
            )
            strict_arms = ["stream_default", "inmem_default", "par_fused_into", "par_fused_inmem"]
            spare_arms = strict_arms + ["par_fused_spare_into", "par_fused_spare_inmem"]
            placements = [
                ("1c_1t", 1, 1, strict_arms),
                ("all_2t", 2, 3, spare_arms),
                ("4c_4t", 4, 4, strict_arms),
                ("all_4t", 4, 5, spare_arms),
            ]
            ab_rows = []
            for cname, cpath in corpora.items():
                ref = json.loads(
                    run(
                        [
                            str(bin_path),
                            "--mode",
                            "stream_default",
                            "--threads",
                            "2",
                            "--file",
                            str(cpath),
                            "--verify-sha",
                        ]
                    ).stdout
                )
                ref_sha = ref["sha256"]
                ref_bytes = ref["out_bytes"]
                for pl, threads, spare, arms in placements:
                    peak_th = {}
                    for arm in arms:
                        vrow = json.loads(
                            run(
                                [
                                    str(bin_path),
                                    "--mode",
                                    arm,
                                    "--threads",
                                    str(threads),
                                    "--spare-cores",
                                    str(spare),
                                    "--file",
                                    str(cpath),
                                    "--verify-sha",
                                    "--expect-bytes",
                                    str(ref_bytes),
                                    "--expect-sha",
                                    ref_sha,
                                ]
                            ).stdout
                        )
                        peak_th[arm] = vrow["peak_os_threads"]
                    for rd in range(2):
                        for k, arm in enumerate(arms):
                            row = json.loads(
                                run(
                                    [
                                        str(bin_path),
                                        "--mode",
                                        arm,
                                        "--threads",
                                        str(threads),
                                        "--spare-cores",
                                        str(spare),
                                        "--file",
                                        str(cpath),
                                        "--expect-bytes",
                                        str(ref_bytes),
                                    ]
                                ).stdout
                            )
                            row.update(
                                {
                                    "build": "default",
                                    "corpus": cname,
                                    "placement": pl,
                                    "round": rd,
                                    "order_pos": k,
                                    "peak_os_threads": peak_th[arm],
                                }
                            )
                            ab_rows.append(row)
            (run_dir / "ab.jsonl").write_text(
                "\n".join(json.dumps(r) for r in ab_rows) + "\n", encoding="utf-8"
            )
            sres = run([sys.executable, str(HERE / "score_lowt.py"), str(run_dir)])
            print(f"  scorer output: {sres.stdout.strip()}")
            assert (run_dir / "report.md").is_file() and (run_dir / "lowt_scores.json").is_file()
            print("  --- Mini smoke report (VM indicative only) ---")
            print((run_dir / "report.md").read_text(encoding="utf-8"))
        finally:
            if not existed and ex_dst.exists():
                ex_dst.unlink()

    print("ALL PASS: validate-bench-par-fused-lowt-i9")
    return 0


if __name__ == "__main__":
    sys.exit(main())
