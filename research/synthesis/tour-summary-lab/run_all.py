#!/usr/bin/env python3
"""One-command reproducibility harness for the Consecutive Tour Summary Synthesis Lab."""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

LAB_DIR = Path(__file__).resolve().parent
STEPS = [
    ("Iteration 0 — Semantic Oracle Self-Check", "oracle.py"),
    ("Iteration 1 — CEGAR Witness Cache & Refutation", "cegar.py"),
    ("Iteration 2a — CEGIS AutoLifter Decomposition", "autolifter.py"),
    ("Iteration 2b — Morita Automatic Weak Right Inversion", "morita.py"),
    ("Iteration 3 — i9-Anchored Pricing & Atlas Comparison", "pricing.py"),
    ("Iteration 4 — Independent Adversarial Audit", "adversarial_audit.py"),
]


def main() -> int:
    for title, script in STEPS:
        print(f"\n==================== {title} ({script}) ====================")
        proc = subprocess.run([sys.executable, str(LAB_DIR / script)], check=False)
        if proc.returncode != 0:
            print(f"FAILED: {script} exited with code {proc.returncode}")
            return proc.returncode
    print("\nALL 6 REPRODUCIBILITY CHECKS PASSED (ZERO FAILURES).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
