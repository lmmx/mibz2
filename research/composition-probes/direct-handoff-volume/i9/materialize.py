#!/usr/bin/env python3
"""Build the four registered files in the pin's private directory during discarded warmup."""

import json
from pathlib import Path
import shutil
import subprocess as sp
import sys
import tempfile

from prepare import HERE, ROOT, cache, check_source, digest, require

DATA = "21f17ee6f953542e4b5af5fb3642739f47c90245"
TEXT = "88178376434fea67bcdb08db1eecc4f73f2ed1f6"
NAMES = ("wikidata", "wikidata-x4", "wikidata-distinct", "text")


def need(rev):
    if sp.run(["git", "cat-file", "-e", rev + "^{commit}"], cwd=ROOT, stderr=sp.DEVNULL).returncode:
        sp.run(
            ["git", "fetch", "--no-tags", "--no-write-fetch-head", "--depth=1", "origin", rev],
            cwd=ROOT,
            check=True,
        )


def file_spec(name):
    desc = json.loads((HERE / f"{name}.json").read_text())
    require(desc["name"] == name, desc)
    return desc


def check_file(path):
    want = file_spec(path.stem)
    require(path.stat().st_size == want["compressed_bytes"], path)
    require(digest(path) == want["compressed_sha256"], path)


def dump_files(repo, work, name):
    out = work / f"{name}.bz2"
    existing = ROOT / "corpora" / out.name
    if existing.is_file() and digest(existing) == file_spec(name)["compressed_sha256"]:
        shutil.copyfile(existing, out)
        return
    need(DATA)
    spec = ROOT / "bench" / f"{name}.json"
    config = json.loads(spec.read_text())
    source = work / "source"
    source.mkdir(exist_ok=True)
    group, tool = ("windows", "windows") if name == "wikidata" else ("chunks", "cut")
    for component in config[group]:
        piece = component["name"] + ".bin"
        key = f"{DATA}:{config[group + '_dir']}/{piece}"
        with (source / piece).open("xb") as f:
            sp.run(["git", "cat-file", "blob", key], cwd=ROOT, stdout=f, check=True)
        require(digest(source / piece) == component["sha256"], piece)
    builder = ROOT / "bench" / (name.replace("-", "_") + ".py")
    sp.run(
        [sys.executable, "-B", builder, "build", spec, source, repo / tool, out],
        cwd=ROOT,
        check=True,
    )


def data(repo):
    destination = repo / "inputs"
    if destination.exists():
        for item in NAMES:
            check_file(destination / f"{item}.bz2")
        return
    with tempfile.TemporaryDirectory(dir=repo, prefix="corpus.") as d:
        work = Path(d)
        for n in ("wikidata", "wikidata-distinct"):
            dump_files(repo, work, n)
        with (work / "wikidata-x4.bz2").open("xb") as out:
            for _ in range(4):
                with (work / "wikidata.bz2").open("rb") as src:
                    shutil.copyfileobj(src, out, 1 << 20)
        need(TEXT)
        sp.run(
            [ROOT / "target" / "release" / "examples" / "ab", "gen", work / "guards", "16"],
            cwd=ROOT,
            check=True,
        )
        (work / "guards" / "text.bz2").rename(work / "text.bz2")
        ready = work / "checked"
        ready.mkdir()
        for name in NAMES:
            f = work / f"{name}.bz2"
            check_file(f)
            f.rename(ready / f.name)
        ready.rename(destination)


if __name__ == "__main__":
    (pin,) = sys.argv[1:]
    check_source(pin)
    data(cache(pin))
