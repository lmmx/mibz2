#!/usr/bin/env python3
"""apart.patch: the change against the frozen joined tree. Digests as ../make.py makes them.

usage: make.py TO                 the first frozen tree, of ../patches/rc1/digests.json (arm j), with apart.patch, into TO; its digest is checked
       make.py --patch JOIN TREE  writes apart.patch and digest.json from the two trees, and applies it to a copy of JOIN to see that TREE comes out"""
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
spec = importlib.util.spec_from_file_location("join_make", HERE.parent / "make.py")
join = importlib.util.module_from_spec(spec)
spec.loader.exec_module(join)
FROZEN = json.loads((HERE.parent / "patches/rc1/digests.json").read_text())["arms"]["j"]


def copy(tree, to):
    shutil.copytree(tree, to, ignore=shutil.ignore_patterns("target", ".git"))


def main():
    a = sys.argv[1:]
    if len(a) == 1:
        to = pathlib.Path(a[0])
        assert not to.exists(), f"{to} is there"
        join.base(to)
        join.apply(HERE.parent / "patches/rc1/j.patch", to)
        assert join.identity(to) == FROZEN["tree"]
        join.apply(HERE / "apart.patch", to)
        assert join.identity(to) == json.loads((HERE / "digest.json").read_text())["tree"]
        return
    assert len(a) == 3 and a[0] == "--patch", __doc__
    was, now = (pathlib.Path(p).resolve() for p in a[1:])
    assert join.identity(was) == FROZEN["tree"], "not the frozen tree"
    with tempfile.TemporaryDirectory(prefix="apart-") as t:
        t = pathlib.Path(t)
        copy(was, t / "a")
        copy(now, t / "b")
        r = subprocess.run(["git", "diff", "--no-index", "--no-color", "--no-renames", "--no-prefix", "--full-index", "a", "b"], cwd=t, stdout=subprocess.PIPE,
                           env={**os.environ, "GIT_CEILING_DIRECTORIES": str(t.parent), "GIT_CONFIG_GLOBAL": "/dev/null"})
        assert r.returncode == 1
        (t / "p").write_bytes(r.stdout)
        join.apply(t / "p", t / "a")
        want = join.identity(now)
        assert join.identity(t / "a") == want
        (HERE / "apart.patch").write_bytes(r.stdout)
    said = {"on": FROZEN["tree"], "tree": want, "patch": hashlib.sha256(r.stdout).hexdigest()}
    (HERE / "digest.json").write_text(json.dumps(said, indent=1) + "\n")
    print(want)


main()
