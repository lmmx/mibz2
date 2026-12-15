"""Replay the checked LF walk against the existing backward walk in one binary."""

import argparse
import subprocess
from pathlib import Path

import transfer


def build(dest, tree="HEAD"):
    transfer.stage(dest, "stock", tree)
    src = dest / "src"
    kernel = (
        (transfer.HERE / "stop.rs")
        .read_text()
        .replace("pub(super) fn ramp_walk", "pub(crate) fn ramp_walk")
    )
    with (src / "bwt.rs").open("a") as f:
        f.write("\nmod stop {\n" + kernel + "\n}\npub(crate) use stop::ramp_walk;\n")
    with (src / "lib.rs").open("a") as f:
        f.write("\n" + (transfer.HERE / "driver.rs").read_text())
    subprocess.run(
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
        check=True,
        cwd=dest,
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("dest", type=Path)
    build(p.parse_args().dest)
