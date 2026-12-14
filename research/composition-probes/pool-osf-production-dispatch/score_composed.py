"""Score bench-pool-dispatch-composed-i9 by the frozen rule of score.py, unchanged.

Usage: python3 score_composed.py BUNDLE_DIR

The composed screen differs from bench-pool-dispatch-i9 only in its pin (README.md,
"Composed screen"), so this is score.py with RECIPE pointed at the composed recipe.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import score  # noqa: E402

score.RECIPE = os.path.join(score.REPO, "bench/cooperative/bench-pool-dispatch-composed-i9.json")

if __name__ == "__main__":
    sys.exit(score.main(sys.argv[1]))
