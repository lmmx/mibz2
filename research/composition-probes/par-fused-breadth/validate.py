#!/usr/bin/env python3
"""Dry-run validator for bench-par-fused-breadth-i9 (invoked by `just validate-bench-par-fused-breadth-i9`).

Verifies:
1. score_breadth.py unit tests pass.
2. run.sh syntax passes `bash -n`.
3. Both baseline (default features) and candidate (--features par-fused) harnesses compile cleanly.
4. Full malformed-input parity suite passes on text, runs, pattern at threads 1, 2, 4.
5. Exact SHA-256 parity + 2-round mini breadth smoke across text, runs, pattern at 1c_1t, 2c_2t,
   and 4c_4t (or available cores) runs cleanly and scores via score_breadth.py.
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
    """Execute the full dry-run validation sequence for bench-par-fused-breadth-i9."""
    print("[1/5] Running score_breadth.py unit tests...")
    run([sys.executable, str(HERE / "test_score_breadth.py")])

    print("[2/5] Checking run.sh syntax...")
    run(["bash", "-n", str(HERE / "run.sh")])

    with tempfile.TemporaryDirectory(prefix="validate-par-fused-breadth-") as tmp:
        td = Path(tmp)
        ex_dst = ROOT / "examples/par_fused_breadth_bench.rs"
        ex_src = HERE / "harness/par_fused_breadth_bench.rs"
        existed = ex_dst.exists()
        shutil.copy2(ex_src, ex_dst)
        try:
            print(
                "[3/5] Building baseline (default) and candidate (--features par-fused) harnesses..."
            )
            base_td = td / "target-base"
            cand_td = td / "target-cand"
            env = dict(os.environ)
            env.pop("RUSTFLAGS", None)
            run(
                [
                    "cargo",
                    "build",
                    "--quiet",
                    "--release",
                    "--example",
                    "par_fused_breadth_bench",
                    "--target-dir",
                    str(base_td),
                ],
                env=env,
            )
            run(
                [
                    "cargo",
                    "build",
                    "--quiet",
                    "--release",
                    "--features",
                    "par-fused",
                    "--example",
                    "par_fused_breadth_bench",
                    "--target-dir",
                    str(cand_td),
                ],
                env=env,
            )
            base_bin = base_td / "release/examples/par_fused_breadth_bench"
            cand_bin = cand_td / "release/examples/par_fused_breadth_bench"

            corpora = {
                "text": CORPUS_DIR / "text.bz2",
                "runs": CORPUS_DIR / "runs.bz2",
                "pattern": CORPUS_DIR / "pattern.bz2",
            }
            files_csv = ",".join(str(p) for p in corpora.values())

            print(
                "[4/5] Running malformed-input error parity suite across text, runs, pattern at 1,2,4T..."
            )
            mres = run(
                [str(cand_bin), "--malformed-suite", "--files", files_csv, "--threads", "1,2,4"]
            )
            mrec = json.loads(mres.stdout.strip())
            mrec["build"] = "default"
            assert mrec["passed"] and mrec["mismatches"] == 0, f"malformed parity failed: {mrec}"
            print(
                f"  malformed suite OK: {mrec['cases']} cases, {mrec['total_checks']} checks, 0 mismatches"
            )

            print(
                "[5/5] Running exactness + 2-round mini breadth smoke across text, runs, pattern (1T, 2T, 4T)..."
            )
            run_dir = td / "smoke-run"
            run_dir.mkdir()
            (run_dir / "malformed_parity.jsonl").write_text(
                json.dumps(mrec) + "\n", encoding="utf-8"
            )
            ab_rows = []
            arms = [
                ("stream_default", base_bin),
                ("inmem_default", base_bin),
                ("par_fused_into", cand_bin),
                ("par_fused_inmem", cand_bin),
            ]
            for cname, cpath in corpora.items():
                ref = json.loads(
                    run(
                        [
                            str(base_bin),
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
                for pl, threads in [("1c_1t", 1), ("2c_2t", 2), ("4c_4t", 4)]:
                    for arm, bpath in arms:
                        run(
                            [
                                str(bpath),
                                "--mode",
                                arm,
                                "--threads",
                                str(threads),
                                "--file",
                                str(cpath),
                                "--verify-sha",
                                "--expect-bytes",
                                str(ref_bytes),
                                "--expect-sha",
                                ref_sha,
                            ]
                        )
                    for rd in range(2):
                        for k, (arm, bpath) in enumerate(arms):
                            row = json.loads(
                                run(
                                    [
                                        str(bpath),
                                        "--mode",
                                        arm,
                                        "--threads",
                                        str(threads),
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
                                }
                            )
                            ab_rows.append(row)
            (run_dir / "ab.jsonl").write_text(
                "\n".join(json.dumps(r) for r in ab_rows) + "\n", encoding="utf-8"
            )
            sres = run([sys.executable, str(HERE / "score_breadth.py"), str(run_dir)])
            print(f"  scorer output: {sres.stdout.strip()}")
            assert (run_dir / "report.md").is_file() and (run_dir / "summary.tsv").is_file()
            print("  --- Mini smoke report (VM indicative only) ---")
            print((run_dir / "report.md").read_text(encoding="utf-8"))
        finally:
            if not existed and ex_dst.exists():
                ex_dst.unlink()

    print("ALL PASS: validate-bench-par-fused-breadth-i9")
    return 0


if __name__ == "__main__":
    sys.exit(main())
