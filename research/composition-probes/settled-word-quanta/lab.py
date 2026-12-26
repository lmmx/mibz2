"""Pinned, disposable builds for settled-word tests. No timers or benchmark hosts."""

import argparse
import bz2
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
BASE = "935239c7f9eabd1a01b87fd8a29988d78bde0fb6"
OLD = "de62367f42d7912b58bc93cbffe32e556aa2a11a"
DATA = "21f17ee6f953542e4b5af5fb3642739f47c90245"
RUST = "58cf8f9c35b355199727627d07ae34a4e2846d67"
FLAGS = {"D": "", "J": "-C llvm-args=-x86-align-branch-boundary=32 "
                         "-C llvm-args=-x86-align-branch=fused+jcc+jmp"}
HOME = Path(os.environ.get("SQ_DIR", REPO / "target/settled-word-quanta")).resolve()
CARGO_FILES = ("src", "tests", "examples", "benches", "Cargo.lock", "Cargo.toml",
               "rust-toolchain.toml", "README.md", ".cargo")
WIKI = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
RAW = "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"


def run(*args, cwd=REPO, **kw):
    return sp.run(args, check=True, cwd=cwd, **kw)


def read(*args, cwd=REPO):
    return run(*args, cwd=cwd, stdout=sp.PIPE).stdout.decode().strip()


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def unpack(dst, rev, *paths):
    dst.mkdir(exist_ok=True, parents=True)
    with sp.Popen(["git", "archive", rev, *paths], cwd=REPO, stdout=sp.PIPE) as p:
        run("tar", "xf", "-", cwd=dst, stdin=p.stdout)
        if p.wait():
            raise ValueError(f"failed to export {rev} {paths}")


def edit(path, old, new):
    s = path.read_text()
    if s.count(old) != 1:
        raise ValueError(f"expected one anchor in {path}: {old!r}")
    path.write_text(s.replace(old, new))


def append(path, code):
    with path.open("a") as f:
        f.write("\n" + code + "\n")


def build(src, name, layout="D"):
    version = read("rustc", "-Vv", cwd=src)
    if f"commit-hash: {RUST}" not in version:
        raise RuntimeError(version)
    out = src / ("target-" + layout)
    env = dict(os.environ, RUSTFLAGS=FLAGS[layout], CARGO_TARGET_DIR=str(out))
    env.pop("CARGO_ENCODED_RUSTFLAGS", None)
    run("cargo", "build", "--offline", "--locked", "--release", "--example",
        name, cwd=src, env=env)
    return out / "release/examples" / name


def fixtures(chunk=None):
    """Reframe complete blocks without recompression, verify bytes against libbzip2."""
    src = HOME / "fixtures"
    unpack(src, BASE, *CARGO_FILES, "bench/wikidata.json", "bench/wikidata-distinct.json")
    name = "wikidata-distinct" if chunk else "wikidata"
    spec = json.loads((src / f"bench/{name}.json").read_text())
    folder = spec["chunks_dir" if chunk else "windows_dir"]
    parts = [c for c in spec["chunks" if chunk else "windows"] if not chunk or c["name"] == chunk]
    assert len(parts) == (1 if chunk else 12)
    paths = [f"{folder}/{c['name']}.bin" for c in parts]
    unpack(src, DATA, *paths)
    for c, path in zip(parts, paths):
        assert digest(src / path) == c["sha256"]
    windows = src / "examples/windows.rs"
    if shutil.which("lbzip2") is None:
        # Same optional external check as regword-elim-split-literal-osf/nibbles/fixtures.py.
        print("lbzip2 executable absent, keeping libbzip2 and Rust oracles", file=sys.stderr)
        s = windows.read_text()
        i = s.index('        let lb = Command::new("lbzip2")')
        j = s.index("        for c in candidates()", i)
        windows.write_text((s[:i] + s[j:]).replace("use std::process::{Command, Stdio};", ""))
    exe = build(src, "windows")
    framed = src / "streams"
    run(exe, framed, *paths, cwd=src)
    stream = HOME / ((chunk or "wikidata") + ".bz2")
    with stream.open("wb") as compressed, stream.with_suffix(".raw").open("wb") as raw:
        for c in parts:
            binary = (framed / (c["name"] + ".blocks.bz2")).read_bytes()
            compressed.write(binary)
            raw.write(bz2.decompress(binary))
    if not chunk:
        assert digest(stream) == spec["corpus_sha256"] == WIKI
        assert digest(stream.with_suffix(".raw")) == RAW
        x4 = HOME / "wikidata-x4.bz2"
        x4.write_bytes(stream.read_bytes() * 4)
        print(x4.name, x4.stat().st_size, digest(x4))
    for file in (stream, stream.with_suffix(".raw")):
        print(file.name, file.stat().st_size, digest(file))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--chunk", choices=[f"c{i:02}" for i in range(8)])
    fixtures(parser.parse_args().chunk)
