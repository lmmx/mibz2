#!/usr/bin/env python3
"""Offline validator for bench-worker-stack-split-flatq-i9 (syntax, schema, harness compile, scorer check)."""
from __future__ import annotations

import json
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent


def main() -> None:
    """Validate recipe shell syntax, schema, harness compilation, and scorer rules."""
    # 1. Bash syntax check on run.sh
    subprocess.run(["bash", "-n", str(HERE / "run.sh")], check=True)

    # 2. Validate prediction.json schema
    pred = json.loads((HERE / "prediction.json").read_text())
    for req in (
        "recipe",
        "baseline_arm",
        "candidate_arm",
        "baseline_features",
        "candidate_features",
        "predictions",
        "frozen_decision_rule",
    ):
        assert req in pred, f"missing {req} in prediction.json"
    assert pred["predictions"]["l2_residency"]["flatq_predicted_fit_blocks"] == 185

    # 3. Validate required files exist
    for rel in (
        "src/runs/split16.rs",
        "src/open/flatq.rs",
        "research/composition-probes/worker-stack-split-flatq/harness/Cargo.toml",
        "research/composition-probes/worker-stack-split-flatq/harness/src/main.rs",
        ".just/worker-stack-split-flatq-i9.just",
    ):
        assert (ROOT / rel).is_file(), f"missing {rel}"

    # 4. Dry-run cargo check on both arm feature combinations
    manifest = str(HERE / "harness" / "Cargo.toml")
    subprocess.run(["cargo", "check", "--quiet", "--manifest-path", manifest], check=True)
    subprocess.run(
        ["cargo", "check", "--quiet", "--manifest-path", manifest, "--features", "split-flatq"],
        check=True,
    )

    # 5. Dry-run score.py on synthetic KEEP and STOP bundles
    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        (d / "prediction.json").write_text((HERE / "prediction.json").read_text())
        (d / "l2_residency_summary.json").write_text(
            json.dumps(
                {
                    "wikidata": {
                        "total_blocks": 431,
                        "admitted_blocks": 233,
                        "l2_limit_kib": 256,
                        "flatq_fits_256k": 185,
                        "outq_fits_256k": 1,
                        "flatq_mean_kib": 230.7,
                        "flatq_p95_kib": 310.0,
                        "outq_mean_kib": 346.0,
                        "outq_p95_kib": 460.0,
                    }
                }
            )
            + "\n"
        )
        lines = ["build\tcell\tround\tarm\twall_ms\tmin_ms\tbytes\trss_kb\tuser_s\tsys_s"]
        for b in ("default", "jcc32"):
            for r in range(1, 13):
                lines.append(
                    f"{b}\twikidata_x4_10t_par_fused\t{r}\tstack\t101.20\t100.90\t838800784\t88000\t0.98\t0.02"
                )
                lines.append(
                    f"{b}\twikidata_x4_10t_par_fused\t{r}\tstack_sf\t95.10\t94.80\t838800784\t89000\t0.92\t0.02"
                )
            for r in range(1, 9):
                lines.append(f"{b}\ttext_10t\t{r}\tstack\t10.00\t9.90\t7937675\t40000\t0.10\t0.01")
                lines.append(f"{b}\ttext_10t\t{r}\tstack_sf\t10.02\t9.92\t7937675\t40000\t0.10\t0.01")
        (d / "timings.tsv").write_text("\n".join(lines) + "\n")
        subprocess.run(
            ["python3", str(HERE / "score.py"), str(d)],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        assert (d / "outcome.txt").read_text().strip() == "KEEP"

        # Synthetic STOP case (regression on wikidata_x4_10t_par_fused)
        bad_lines = [line.replace("\tstack_sf\t95.10\t94.80", "\tstack_sf\t101.50\t101.20") for line in lines]
        (d / "timings.tsv").write_text("\n".join(bad_lines) + "\n")
        subprocess.run(
            ["python3", str(HERE / "score.py"), str(d)],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        assert (d / "outcome.txt").read_text().strip() == "STOP"

    print("validate-bench-worker-stack-split-flatq-i9: OK")


if __name__ == "__main__":
    main()
