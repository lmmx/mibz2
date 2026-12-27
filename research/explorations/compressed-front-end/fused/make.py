#!/usr/bin/env python3
"""The decoder with the fused front end: a lean Huffman lane whose lookups share one loop with the block's own literal front, and a
worker's memory arranged so that no input makes it larger than the shipped one's.

usage: make.py [TO] [--on PATCH] [--alone] [--marks] [--probe]    writes the source tree TO (target/cfe-fused/src)
       make.py --patches                                          writes patches/fused.patch and patches/digests.json

--on: on another arm's patch (../join/patches/other-branch). --alone: no front is begun beside the lane, for prices of the loop itself.
--marks, --probe: as ../join/make.py. The files under src/ are the source; pool.patch has what changes in the shipped files. `take.sh`
takes both from a tree that was worked on.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("join_make", HERE.parent / "join/make.py")
join = importlib.util.module_from_spec(spec)
spec.loader.exec_module(join)


def sources():
    return sorted(p for p in (HERE / "src").rglob("*") if p.is_file()) + [HERE / "pool.patch"]


def make(tree, on=None, alone=False, marks=False, probe=False):
    """The whole source tree, new, in `tree`."""
    join.base(tree)
    if on:
        join.apply(on, tree)
    join.apply(HERE / "pool.patch", tree)
    shutil.copy(HERE / "src/joined.rs", tree / "src/joined.rs")
    shutil.copytree(HERE / "src/joined", tree / "src/joined")
    shutil.copy(HERE / "src/pool_tests.rs", tree / "src/placed/contiguous/pool_tests.rs")
    if alone:
        t = join.Text("front.rs", (tree / "src/joined/front.rs").read_text())
        t.put("        let rows = if job.until.saturating_sub(job.bit) >= FULL\n", "        let rows = if false && job.until.saturating_sub(job.bit) >= FULL\n")
        (tree / "src/joined/front.rs").write_text(t.s)
    if marks:
        join.put_marks(tree, True)
    if probe:
        join.put_probe(tree)
    # by the toolchain that the tree pins, so everywhere the same
    subprocess.run(["rustfmt", "--edition", "2021", "--config", "skip_children=true", "src/joined.rs", "src/placed/contiguous.rs",
                    "src/placed/contiguous/pool_tests.rs", *sorted(str(p.relative_to(tree)) for p in (tree / "src/joined").glob("*.rs"))], cwd=tree, check=True)


def patches(tmp):
    join.base(tmp / "a")
    make(tmp / "b")
    r = subprocess.run(["git", "diff", "--no-index", "--no-color", "--no-renames", "--no-prefix", "--full-index", "a", "b"], cwd=tmp, stdout=subprocess.PIPE,
                       env={**os.environ, "GIT_CEILING_DIRECTORIES": str(tmp.parent), "GIT_CONFIG_GLOBAL": "/dev/null"})
    assert r.returncode == 1
    out = tmp / "fused.patch"
    out.write_bytes(r.stdout)
    # and back: the patch on a new base must give the same tree
    join.base(tmp / "c")
    join.apply(out, tmp / "c")
    want = join.identity(tmp / "b")
    assert join.identity(tmp / "c") == want != join.STOCK
    (HERE / "patches").mkdir(exist_ok=True)
    shutil.copy(out, HERE / "patches/fused.patch")
    said = {"base": join.BASE, "stock": join.STOCK, "sources": {p.relative_to(HERE).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in sources()},
            "arms": {"fused": {"tree": want, "patch": hashlib.sha256(r.stdout).hexdigest()}}}
    (HERE / "patches/digests.json").write_text(json.dumps(said, indent=1) + "\n")
    print("fused", want)


if __name__ == "__main__":
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("to", nargs="?", type=pathlib.Path)
    a.add_argument("--on", type=pathlib.Path)
    a.add_argument("--alone", action="store_true")
    a.add_argument("--marks", action="store_true")
    a.add_argument("--probe", action="store_true")
    a.add_argument("--patches", action="store_true")
    a = a.parse_args()
    with tempfile.TemporaryDirectory(prefix="fused-") as tmp:
        tmp = pathlib.Path(tmp).resolve()
        if a.patches:
            patches(tmp)
            sys.exit()
        make(tmp / "tree", a.on, a.alone, a.marks, a.probe)
        to = (a.to or join.ROOT / "target/cfe-fused/src").resolve()
        join.place(tmp / "tree", to)
        print(to, join.identity(to))
