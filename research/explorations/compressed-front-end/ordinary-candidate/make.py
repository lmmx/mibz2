#!/usr/bin/env python3
"""The decoder with four changes to the ordinary route, that of text and binaries: a records front by traced windows, one question to the
open kernel for a block (by vectors), the table filled by rows, and RLE1's runs found by a list of places.

usage: make.py [TO] [--marks]    writes the source tree TO (target/cfe-text/src)
       make.py --patches         writes patches/ordinary.patch and patches/digests.json

--marks: marks at the stage boundaries for the tracer (tests/marks.py), for prices only. The files under src/ are the new ones, each at its
place in the crate's own src; shipped.patch has what changes in the shipped files. `take.sh` takes both from a tree that was worked on.
The base is a commit from git (`../join/make.py`; JOIN in the environment stands for that directory).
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
spec = importlib.util.spec_from_file_location("join_make", pathlib.Path(os.environ.get("JOIN", HERE.parent / "join")) / "make.py")
join = importlib.util.module_from_spec(spec)
spec.loader.exec_module(join)


def new():
    return sorted(p for p in (HERE / "src").rglob("*") if p.is_file())


def make(tree, marks=False):
    """The whole source tree, new, in `tree`."""
    join.base(tree)
    join.apply(HERE / "shipped.patch", tree)
    for p in new():
        to = tree / p.relative_to(HERE)
        assert not to.exists(), f"{to}: the shipped source has this file"
        to.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(p, to)
    # by the toolchain that the tree pins: what is there is as that leaves it
    subprocess.run(["rustfmt", "--check", "--edition", "2021", "--config", "skip_children=true", *(str(p.relative_to(HERE)) for p in new())], cwd=tree, check=True)
    if marks:
        subprocess.run([sys.executable, str(HERE / "tests/marks.py"), str(tree), str(join.HERE.parent / "shipped/make.py")], check=True)


def patches(tmp):
    join.base(tmp / "a")
    make(tmp / "b")
    r = subprocess.run(["git", "diff", "--no-index", "--no-color", "--no-renames", "--no-prefix", "--full-index", "a", "b"], cwd=tmp, stdout=subprocess.PIPE,
                       env={**os.environ, "GIT_CEILING_DIRECTORIES": str(tmp.parent), "GIT_CONFIG_GLOBAL": "/dev/null"})
    assert r.returncode == 1
    out = tmp / "ordinary.patch"
    out.write_bytes(r.stdout)
    # and back: the patch on a new base must give the same tree
    join.base(tmp / "c")
    join.apply(out, tmp / "c")
    want = join.identity(tmp / "b")
    assert join.identity(tmp / "c") == want != join.STOCK
    (HERE / "patches").mkdir(exist_ok=True)
    shutil.copy(out, HERE / "patches/ordinary.patch")
    said = {"base": join.BASE, "stock": join.STOCK,
            "sources": {p.relative_to(HERE).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in [*new(), HERE / "shipped.patch"]},
            "arms": {"ordinary": {"tree": want, "patch": hashlib.sha256(r.stdout).hexdigest()}}}
    (HERE / "patches/digests.json").write_text(json.dumps(said, indent=1) + "\n")
    print("ordinary", want)


if __name__ == "__main__":
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("to", nargs="?", type=pathlib.Path)
    a.add_argument("--marks", action="store_true")
    a.add_argument("--patches", action="store_true")
    a = a.parse_args()
    with tempfile.TemporaryDirectory(prefix="ordinary-") as tmp:
        tmp = pathlib.Path(tmp).resolve()
        if a.patches:
            patches(tmp)
            sys.exit()
        make(tmp / "tree", a.marks)
        to = (a.to or join.ROOT / "target/cfe-text/src").resolve()
        join.place(tmp / "tree", to)
        print(to, join.identity(to))
