"""Score the OSF default-decoder i9 adoption panels by ADOPTION.md's frozen C6 rule.

    python3 research/composition-probes/osf-production-port/adopt/adopt.py WIKI.tar.gz TEXT.tar.gz RUNS.tar.gz PATTERN.tar.gz
    python3 research/composition-probes/osf-production-port/adopt/adopt.py --samples SAMPLES.jsonl

The rule, the bundle checks and the table are #2663's reviewed adoption scorer
(research/composition-probes/a6a-v2-transfer/adopt.py), imported unchanged. Only the four panel
names differ: each final bundle must be the committed plan of bench-osf-adopt-i9, -text, -runs
and -pattern, in that order. `--samples` scores raw `ab run` records (a rehearsal; never
evidence).
"""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "research" / "composition-probes" / "a6a-v2-transfer"))

import adopt as base  # noqa: E402

PANELS = (
    "bench-osf-adopt-i9",
    "bench-osf-adopt-i9-text",
    "bench-osf-adopt-i9-runs",
    "bench-osf-adopt-i9-pattern",
)


def main(argv):
    """Score the four final bundles (or rehearsal samples) with the A6a rule and these panels."""
    if len(argv) == 4:
        samples = [s for b, r in zip(argv, PANELS) for s in base.load(b, r)]
        base.score.load_samples = lambda _path, _s=samples: _s
        return base.main(["--samples", "-"])
    if len(argv) == 2 and argv[0] == "--samples":
        return base.main(argv)
    raise SystemExit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
