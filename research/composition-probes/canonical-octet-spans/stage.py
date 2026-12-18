"""Reproduce the release scanner in an isolated Rust binary."""

import argparse
import hashlib
import os
import subprocess as sp
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "0f3763b5766a79e2bdecd3658cd95af6f1f54aa3"


def splice(s, x, y):
    assert s.count(x) == 1, x
    return s.replace(x, y)


def overlay(src, role):
    if role == "stock":
        return
    assert role == "mask"
    f = src / "huff.rs"
    s = f.read_text()
    s = splice(s, "    multi: bool,", "    multi: bool,\n    sevens:Option<(u64,u64)>,")
    s = splice(
        s,
        "            multi: false,",
        "            multi: false,\n            sevens:None,",
    )
    k = "            self.fill_triples(min_l as u32);\n        }"
    s = splice(
        s,
        k,
        k
        + "\n        self.sevens=if min_l>=6 && counts[7]>=96 { self.certify() } else { None };",
    )
    k = "        } else {\n            // `SINGLE_STEPS`"
    s = splice(s, k, (HERE / "loop.rs.in").read_text() + k)
    f.write_text(s + "\n" + (HERE / "plane.rs").read_text())


def stage(dest, role):
    assert __debug__ and (ROOT / "target").resolve() in dest.resolve().parents
    dest.mkdir(parents=True)
    archive = sp.check_output(
        ["git", "archive", BASE, "src", "Cargo.toml", "README.md"], cwd=ROOT
    )
    sp.run(["tar", "-x", "-C", dest], input=archive, check=True)
    overlay(dest / "src", role)
    with (dest / "src/lib.rs").open("a") as f:
        f.write("\n" + (HERE / "driver.rs").read_text())
    env = os.environ.copy()
    env["CARGO_PKG_VERSION"] = "0.5.30"
    sp.run(
        [
            "rustc",
            "--edition=2021",
            "-Copt-level=3",
            "-Ccodegen-units=1",
            "-Ctarget-cpu=haswell",
            "-Cllvm-args=-x86-branches-within-32B-boundaries",
            "--cfg",
            'feature="out-scratch-flat"',
            "--crate-name",
            "mibz2",
            "src/lib.rs",
            "-o",
            "probe",
        ],
        cwd=dest,
        env=env,
        check=True,
    )
    print(role, hashlib.sha256((dest / "probe").read_bytes()).hexdigest())


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("dest", type=Path)
    p.add_argument("role")
    args = p.parse_args()
    stage(args.dest, args.role)
