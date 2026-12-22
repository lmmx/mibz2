#!/usr/bin/env python3
"""Distinct-block retention census. Builds a scratch copy of the crate under
target/dbr-census/ (the checkout's src/ is never touched), injects census_mod.rs as
`dbr_census` (and makes open::within_cap and Kernel::try_run_with reachable from it), builds
census_bin.rs, and runs it on NAME=PATH streams. Usage: census.py OUT.tsv NAME=PATH...
"""
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = ROOT / "target" / "dbr-census"


def main() -> None:
    out, specs = sys.argv[1], sys.argv[2:]
    tree = WORK / "src_tree"
    if tree.exists():
        shutil.rmtree(tree)
    tree.mkdir(parents=True)
    for fn in ("Cargo.toml", "Cargo.lock", "README.md"):
        shutil.copy2(ROOT / fn, tree / fn)
    for dn in ("src", "examples", "tests", "benches"):
        if (ROOT / dn).exists():
            shutil.copytree(ROOT / dn, tree / dn)
    (tree / "src" / "dbr_census.rs").write_text((HERE / "census_mod.rs").read_text())
    (tree / "src" / "bin").mkdir(exist_ok=True)
    (tree / "src" / "bin" / "dbr_census.rs").write_text((HERE / "census_bin.rs").read_text())
    lib = tree / "src" / "lib.rs"
    lib.write_text(lib.read_text() + "\n#[doc(hidden)]\npub mod dbr_census;\n")
    op = tree / "src" / "open.rs"
    t = op.read_text()
    t2 = t.replace("\nfn within_cap(records: &[u16]", "\npub(crate) fn within_cap(records: &[u16]", 1)
    assert t2 != t, "within_cap signature moved"
    op.write_text(t2)
    env = dict(os.environ, CARGO_TARGET_DIR=str(WORK / "target"))
    subprocess.run(["cargo", "build", "--release", "--locked", "--manifest-path", str(tree / "Cargo.toml"),
                    "--bin", "dbr_census"], cwd=tree, env=env, check=True)
    exe = WORK / "target" / "release" / "dbr_census"
    with open(out, "w") as f:
        subprocess.run([str(exe), *specs], cwd=ROOT, stdout=f, check=True)


if __name__ == "__main__":
    main()
