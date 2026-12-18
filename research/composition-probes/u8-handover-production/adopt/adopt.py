"""Score the u8-handover default-decoder i9 adoption panels by ADOPTION.md's frozen C6 rule.

    python3 research/composition-probes/u8-handover-production/adopt/adopt.py WIKI.tar.gz TEXT.tar.gz RUNS.tar.gz PATTERN.tar.gz
    python3 research/composition-probes/u8-handover-production/adopt/adopt.py --samples SAMPLES.jsonl
    python3 research/composition-probes/u8-handover-production/adopt/adopt.py --carry COMMIT

The rule, the bundle checks and the table are #2663's reviewed adoption scorer
(research/composition-probes/a6a-v2-transfer/adopt.py), imported unchanged. Two things are
added here:
- each final bundle must be the committed plan of bench-u8h-adopt-i9, -text, -runs and -pattern,
  in that order;
- all four bundles must name one pin whose decoder inputs equal CANDIDATE's (`same_decoder`).

`--samples` scores raw `ab run` records (a rehearsal; never evidence). `--carry COMMIT` exits 0
iff COMMIT's decoder inputs equal CANDIDATE's, ADOPTION.md's carry test for an integration head.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "research" / "composition-probes" / "a6a-v2-transfer"))

import adopt as base  # noqa: E402

PANELS = (
    "bench-u8h-adopt-i9",
    "bench-u8h-adopt-i9-text",
    "bench-u8h-adopt-i9-runs",
    "bench-u8h-adopt-i9-pattern",
)
CANDIDATE = json.loads((ROOT / "bench" / "cooperative" / f"{PANELS[0]}.json").read_text())["roles"][
    "candidate"
]
# What builds the measured decoder: any difference here is a different candidate.
DECODER_PATHS = (
    "src",
    "Cargo.lock",
    "build.rs",
    "rust-toolchain.toml",
    ".cargo/config.toml",
    ".cargo/config",
)


def git(*args):
    """Run git in the repository; its stdout, or raise."""
    return subprocess.run(
        ["git", "-C", str(ROOT), *args], check=True, capture_output=True, text=True
    ).stdout


def have(commit):
    """Make sure COMMIT is present, fetching it once if not."""
    if subprocess.run(["git", "-C", str(ROOT), "cat-file", "-e", f"{commit}^{{commit}}"]).returncode:
        git("fetch", "-q", "origin", commit)


def manifest(commit):
    """COMMIT's Cargo.toml without the `exclude` list: packaging metadata that builds nothing."""
    text = git("show", f"{commit}:Cargo.toml")
    return re.sub(r"(?ms)^exclude = \[.*?^\]\n", "", text)


def same_decoder(a, b):
    """True iff commits A and B build the same decoder: DECODER_PATHS byte-identical and
    Cargo.toml identical apart from its `exclude` list."""
    have(a)
    have(b)
    diff = subprocess.run(["git", "-C", str(ROOT), "diff", "--quiet", a, b, "--", *DECODER_PATHS])
    return diff.returncode == 0 and manifest(a) == manifest(b)


def pin_of(tarball):
    """The pin a final bundle's identity.json names."""
    with tarfile.open(tarball, mode="r:gz") as tf:
        for m in tf.getmembers():
            if m.name.endswith("/identity.json") and m.name.count("/") == 1:
                return json.load(tf.extractfile(m))["pin"]
    raise SystemExit(f"{tarball}: no identity.json")


def main(argv):
    """Score the four final bundles (or rehearsal samples), or run the carry test."""
    if len(argv) == 2 and argv[0] == "--carry":
        ok = same_decoder(CANDIDATE, argv[1])
        print(f"carry {'holds' if ok else 'FAILS'}: {argv[1]} against candidate {CANDIDATE}")
        raise SystemExit(0 if ok else 1)
    if len(argv) == 4:
        pins = {pin_of(b) for b in argv}
        if len(pins) != 1:
            raise SystemExit(f"bundles name different pins: {sorted(pins)}")
        (pin,) = pins
        if not same_decoder(CANDIDATE, pin):
            raise SystemExit(f"pin {pin} does not build candidate {CANDIDATE}'s decoder")
        samples = [s for b, r in zip(argv, PANELS) for s in base.load(b, r)]
        base.score.load_samples = lambda _path, _s=samples: _s
        return base.main(["--samples", "-"])
    if len(argv) == 2 and argv[0] == "--samples":
        return base.main(argv)
    raise SystemExit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
