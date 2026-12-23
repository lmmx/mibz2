"""Retain the actual staged release-test outcomes, omitting build and timing noise."""
from pathlib import Path
import sys

from measure import RESULTS


def save(path):
    lines = path.read_text().splitlines()
    outcomes = [s for s in lines if s.startswith("test ") and
                (" ... ok" in s or " ... ignored" in s or " ... FAILED" in s)]
    [summary] = [s.split("; finished")[0] for s in lines if s.startswith("test result:")]
    n_ok = sum(s.startswith("test open::") and s.endswith(" ... ok") for s in outcomes)
    n_ignored = sum(s.startswith("test open::") and " ... ignored" in s for s in outcomes)
    checks = [s for s in outcomes if "out_tail_tour::program::checks::" in s]
    with (RESULTS / "tests.txt").open("x") as f:
        print("Q release, arm_ew_full, out-scratch-flat, pooled-division", file=f)
        print(summary, file=f)
        print("Open", n_ok, "passed", n_ignored, "ignored", file=f)
        print(*sorted(outcomes), sep="\n", file=f)
    assert summary.startswith("test result: ok.") and "0 failed;" in summary
    assert n_ok == 60 and n_ignored == 5 and len(checks) == 4
    assert all(s.endswith(" ... ok") for s in checks)


if __name__ == "__main__":
    save(Path(sys.argv[1]))
