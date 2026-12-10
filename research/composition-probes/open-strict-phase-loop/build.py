"""Create isolated pinned snapshots; never modify production sources."""

import difflib
import io
import os
from pathlib import Path
import subprocess
import sys
import tarfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "58992a30071d5aa6b70c1efeaa6f23e150aa5a69"
GATE = """            if !SPIRALS && L::STRIDE == 4 && x != y {
                let (winner, loser, width, cut, side) = if aw > bw {
                    (x, y, aw, bw, 1)
                } else {
                    (y, x, bw, aw, 0)
                };
                if cut > 0 && width > cut + 1 {
                    let p = Narrow::prev(self.a, loser, side);
                    let second = self.width(p);
                    if p != winner && second > 0 && second < width - cut
                        && (self.a.len() - self.top) / RULE >= (width - 1) as usize
                    {
                        if side == 1 {
                            self.strict_range::<1>(winner, loser, width, &mut left, &mut taken);
                        } else {
                            self.strict_range::<0>(winner, loser, width, &mut left, &mut taken);
                        }
                        continue;
                    }
                }
            }
"""


def prepare(arm):
    """Extract one fresh control or strict-loop source snapshot."""
    dest = ROOT / "target/open-strict-phase-loop" / arm
    dest.mkdir(parents=True)
    archive = subprocess.check_output(
        [
            "git",
            "archive",
            BASE,
            "Cargo.toml",
            "Cargo.lock",
            "src",
            "examples",
            "tests",
            "benches",
            "README.md",
        ],
        cwd=ROOT,
    )
    tarfile.open(fileobj=io.BytesIO(archive)).extractall(dest, filter="data")
    path = dest / "src/open/endpoint.rs"
    before = path.read_text()
    after = before
    if arm != "base":
        marker = "    /// The elimination's steps until `remaining` is 0"
        assert after.count(marker) == 1
        after = after.replace(marker, (HERE / "strict.inc").read_text() + marker)
        marker = "            let w = aw.min(bw);"
        assert after.count(marker) == 2
        after = after.replace(marker, GATE + marker, 1)
    if arm == "mirrored":
        after = after.replace(GATE, (HERE / "mirrored-gate.inc").read_text())
    if arm == "hoisted":
        start = after.index("    /// A certified run")
        end = after.index("    /// The elimination's steps", start)
        phase = after[start:end]
        phase = phase.replace(
            "        let initial = remainder;",
            """        let fixed = self.word(winner);
        let fixed_id = fixed & ID_MASK;
        let tag = fixed >> ID_BITS;
        let fixed_len = if tag < SATURATED { tag } else { self.len(fixed_id) };
        let mut payload = None;
        let initial = remainder;""",
        )
        old = """            let word = if SIDE == 1 {
                self.join(self.word(winner), self.word(loser))
            } else {
                self.join(self.word(loser), self.word(winner))
            };"""
        assert phase.count(old) == 1
        phase = phase.replace(
            old,
            """            let word = self.join_fixed::<SIDE>(
                fixed, fixed_id, fixed_len, &mut payload, self.word(loser),
            );""",
        )
        after = after[:start] + (HERE / "fixed-join.inc").read_text() + phase + after[end:]
    path.write_text(after)
    (HERE / f"{arm}.patch").write_text(
        "".join(
            difflib.unified_diff(
                before.splitlines(True),
                after.splitlines(True),
                fromfile="a/src/open/endpoint.rs",
                tofile="b/src/open/endpoint.rs",
            )
        )
    )
    (dest / "examples/endpoint_direct_tie.rs").write_bytes(
        (HERE / "endpoint_direct_tie.rs").read_bytes()
    )
    (dest / "src/open/checks.rs").write_bytes((HERE / "checks.rs").read_bytes())
    return dest


if __name__ == "__main__":
    arm = sys.argv[1]
    assert arm in ("base", "minimal", "mirrored", "hoisted")
    dest = prepare(arm)
    env = {
        **os.environ,
        "RUSTUP_TOOLCHAIN": "1.99.1",
        "CARGO_BUILD_JOBS": "2",
        "CARGO_PROFILE_RELEASE_DEBUG": "2",
    }
    with (HERE / "results" / f"{arm}-build.log").open("w") as log:
        subprocess.run(
            [
                "cargo",
                "build",
                "--locked",
                "--release",
                "--manifest-path",
                str(dest / "Cargo.toml"),
                "--example",
                "endpoint_direct_tie",
            ],
            env=env,
            stdout=log,
            stderr=subprocess.STDOUT,
            check=True,
        )
    print(dest)
