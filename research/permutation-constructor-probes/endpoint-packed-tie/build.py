#!/usr/bin/env python3
"""Build immutable master snapshots, with only the explicit packed tie arm changed."""

import difflib
import io
import os
from pathlib import Path
import subprocess
import sys
import tarfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "cae52bc5cc3cff0d8d35d90b2b90c19ef5249499"
METHOD = """    /// Final packed source replacement and image pop for a proper tie.
    /// All aliased destinations are combined before writing; y is retired.
    #[inline(always)]
    fn packed_tie(&mut self, x: u32, y: u32) {
        let xi = x as usize * 4;
        let yi = y as usize * 4;
        let yw = self.a[yi];
        let u = (yw & 0xffff) as usize * 4;
        let v = (yw >> 16) as usize * 4;
        if v == xi {
            // u,y,x -> u,x; x remains the source tail.
            if u == 0 {
                self.a[0] = x | (x << 16);
            } else {
                self.a[u] = (self.a[u] & 0xffff) | (x << 16);
            }
            self.a[xi] = (u / 4) as u32;
        } else {
            let p = (self.a[xi] & 0xffff) as usize * 4;
            if u == 0 {
                self.a[0] = (p / 4) as u32 | (x << 16);
            } else {
                self.a[0] = (self.a[0] & 0xffff0000) | (p / 4) as u32;
                self.a[u] = (self.a[u] & 0xffff) | (x << 16);
            }
            if v == p {
                self.a[p] = x;
            } else {
                self.a[p] &= 0xffff;
                self.a[v] = (self.a[v] & 0xffff0000) | x;
            }
            self.a[xi] = yw;
        }
        let q = (self.a[yi + 1] & 0xffff) as usize * 4;
        // x != y, so the image list has another node and q != 0.
        self.a[q + 1] &= 0xffff;
        self.a[1] = (self.a[1] & 0xffff0000) | (q / 4) as u32;
    }

"""
OLD = """            if aw <= bw {
                self.pop_tail(x, 0);"""
NEW = """            if aw == bw && L::STRIDE == 4 {
                self.packed_tie(x, y);
                self.set_word(x, word);
            } else if aw <= bw {
                self.pop_tail(x, 0);"""


def candidate(s):
    """Apply the first explicit packed-word arm to unchanged master source."""
    assert s.count(OLD) == 1
    marker = "    #[inline(always)]\n    fn rule(&self, w: u32) -> usize {"
    assert s.count(marker) == 1
    return s.replace(marker, METHOD + marker).replace(OLD, NEW)


def main():
    """Create and compile one fresh snapshot with its exact source patch."""
    arm = sys.argv[1]
    assert arm in ("base", "candidate", "nested")
    dest = ROOT / "target/endpoint-packed-tie" / arm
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
    if arm != "base":
        after = candidate(before)
        if arm == "nested":
            start = after.index("            if aw == bw && L::STRIDE == 4 {")
            end = after.index("            } else {\n                self.pop_tail(y, 1);", start)
            after = (
                after[:start]
                + """            if aw <= bw {
                if aw == bw && L::STRIDE == 4 {
                    self.packed_tie(x, y);
                    self.set_word(x, word);
                } else {
                    self.pop_tail(x, 0);
                    self.insert(y, x, 0);
                    self.set_word(x, word);
                    if aw == bw {
                        self.cut(y, 0);
                        self.pop_tail(y, 1);
                    } else {
                        self.set_width(y, bw - w);
                    }
                }
"""
                + after[end:]
            )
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
    env = {
        **os.environ,
        "RUSTUP_TOOLCHAIN": "1.99.1",
        "CARGO_BUILD_JOBS": "2",
        "CARGO_PROFILE_RELEASE_DEBUG": "2",
    }
    with (HERE / "results" / f"{arm}-build.log").open("w") as f:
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
            stdout=f,
            stderr=subprocess.STDOUT,
            check=True,
        )
    print(dest)


if __name__ == "__main__":
    main()
