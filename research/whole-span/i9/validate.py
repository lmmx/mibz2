#!/usr/bin/env python3
"""Offline validator for bench-split-flatq-i9 (syntax, prediction.json schema, scorer unit check)."""
from __future__ import annotations

import json
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent


def main() -> None:
    # 1. Bash syntax check on run.sh
    subprocess.run(["bash", "-n", str(HERE / "run.sh")], check=True)
    # 2. Validate prediction.json schema
    pred = json.loads((HERE / "prediction.json").read_text())
    for req in ("recipe", "feature", "baseline_features", "candidate_features", "frozen_decision_rule"):
        assert req in pred, f"missing {req} in prediction.json"
    # 3. Validate required files exist
    for rel in (
        "src/runs/split16.rs",
        "src/open/flatq.rs",
        "research/whole-span/e2e-runner/Cargo.toml",
        "research/whole-span/e2e-runner/src/main.rs",
        ".just/split-flatq-i9.just",
    ):
        assert (ROOT / rel).is_file(), f"missing {rel}"
    # 4. Dry-run score.py on synthetic CONFIRM bundle
    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        (d / "prediction.json").write_text((HERE / "prediction.json").read_text())
        lines = ["build\tcell\tround\tarm\twall_ms\tmin_ms\tbytes\trss_kb\tuser_s\tsys_s"]
        for b in ("default", "jcc32"):
            for r in range(1, 13):
                lines.append(f"{b}\twikidata_x4_10t\t{r}\tbase\t109.10\t108.90\t838800784\t88000\t1.05\t0.02")
                lines.append(f"{b}\twikidata_x4_10t\t{r}\tcand\t102.50\t102.30\t838800784\t89000\t0.98\t0.02")
            for r in range(1, 9):
                lines.append(f"{b}\ttext_10t\t{r}\tbase\t10.00\t9.90\t7937675\t40000\t0.10\t0.01")
                lines.append(f"{b}\ttext_10t\t{r}\tcand\t10.05\t9.95\t7937675\t40000\t0.10\t0.01")
        (d / "timings.tsv").write_text("\n".join(lines) + "\n")
        subprocess.run(["python3", str(HERE / "score.py"), str(d)], check=True, stdout=subprocess.DEVNULL)
        assert (d / "outcome.txt").read_text().strip() == "CONFIRM"
    print("validate-bench-split-flatq-i9: OK")


if __name__ == "__main__":
    main()
