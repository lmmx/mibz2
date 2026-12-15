"""Build outside the checkout source tree, with a dispatch before the existing walk."""

import shutil
import subprocess
import sys
from pathlib import Path

p = Path(__file__).resolve().parent
root = p.parents[2]
base = root / "target" / "sentinel-tour"
base.mkdir(parents=True, exist_ok=True)
lean = "--lean" in sys.argv
if lean:
    sys.argv.remove("--lean")
flags = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-Cdebuginfo=line-tables-only",
] + sys.argv[1:]


def call(args):
    print(" ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


src = base / "src"
shutil.copytree(root / "src", src, dirs_exist_ok=True)


def build(target):
    lib = base / ("lib" + target + ".rlib")
    call(
        [
            "rustc",
            *flags,
            "--crate-type=rlib",
            "--crate-name=mibz2",
            src / "lib.rs",
            "-o",
            lib,
        ]
    )
    call(
        [
            "rustc",
            *flags,
            "-Clto=fat",
            "--extern",
            "mibz2=" + str(lib),
            p / "driver.rs",
            "-o",
            base / target,
        ]
        + (["--cfg", "overlay"] if target == "paired" else [])
        + (["--cfg", "lean"] if lean and target == "paired" else [])
    )


def swap(path, old, new):
    path = src / path
    text = path.read_text()
    if text.count(old) != 1:
        raise ValueError("no unique target " + old)
    path.write_text(text.replace(old, new))


build("stock")
swap(
    "open.rs",
    "    lanes: lanes::Arena,",
    "    lanes: lanes::Arena,\n    tour: sentinel::Arena,",
)
site = "        let use_lanes = self.predecessor.is_none()"
swap(
    "open.rs",
    site,
    """        if self.tour.try_walk(
            &mut self.edges[..m],self.predecessor.is_none() && self.extra.is_empty(),mark,bits,
            &self.inline16,&self.lens,&self.spelling,n,out){return;}
"""
    + site,
)
with (src / "open.rs").open("a") as f:
    f.write("\npub mod sentinel;\n")
shutil.copy(p / ("lean.rs" if lean else "sentinel.rs"), src / "open" / "sentinel.rs")
with (src / "lib.rs").open("a") as f:
    f.write("\npub use open::sentinel::{configure,stats};\n")
build("paired")
