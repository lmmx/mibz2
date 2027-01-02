#!/usr/bin/env python3
"""Build pinned baseline/candidate ab binaries in D and JCC32 layouts for bench-inmem-high-concurrency-i9."""

import bz2
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
COMPILER = "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
JCC32 = "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
STOCK = "66b7e2799e7786248da6f815b08188cbe3723860"
CAND = "b5ea7637c303896b1799540e22b551772da8fa31"

SOURCES = {
    "stock": STOCK,
    "cand": CAND,
}
TREE = [
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "README.md",
    "src",
    "examples",
    "tests",
    "benches",
]
WIKIDATA = ROOT / "corpora/wikidata.bz2"
X4_SHA = "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"
JSON_SHA = "56d336e5d44eff313df17fb851033658922c09c1f5ab5f528ba01c9d28c0a444"

# Checked-in & canonical corpora with exact expected ab blake3-64 hashes.
INPUTS = {
    "wikidata-x4": (None, "0bb184f44d120804"),
    "wikidata": (WIKIDATA, "a8830caee5c511a6"),
    "text": (
        ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
        "fc777964fd9417b8",
    ),
    "runs": (
        ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
        "2327458fba6bc7db",
    ),
    "pattern": (
        ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2",
        "ef99ff17b498f7af",
    ),
    "pattern-gen": (
        ROOT / "research/composition-probes/inmem-low-threads/i9/pattern-gen.bz2",
        "7a63ce698ad422c9",
    ),
    "json-x16": (None, "d8ef34d5d1890120"),
    "records": (ROOT / "research/pooled-division/corpora/records.bz2", "077c6c54f38afda7"),
    "random": (ROOT / "research/pooled-division/corpora/random.bz2", "bb2c86aa2b3fdab2"),
    "onebyte": (
        ROOT / "research/composition-probes/middle-workers-open/onebyte.bz2",
        "1aa4610b00f53f56",
    ),
}


def sha256(path: Path) -> str:
    """Digest of a file."""
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def records_json() -> bytes:
    """Short JSON records, whose blocks the rank route declines: 144 blocks of them."""
    out, i = bytearray(), 0
    while len(out) < 8_000_000:
        v = (i * 2654435761 & 0xFFFFFFFF) % 977
        out += b'{"id":"Q%d","v":%d,"s":"alpha beta gamma %d"}\n' % (i, v, i % 37)
        i += 1
    return bz2.compress(bytes(out), 9) * 16


def made(name: str, cache: Path) -> Path | None:
    """The input `name`, written into the cache once; None without the corpus it is made from."""
    want = {"wikidata-x4": X4_SHA, "json-x16": JSON_SHA}[name]
    out = cache / f"{name}.bz2"
    if out.is_file() and sha256(out) == want:
        return out
    if name == "wikidata-x4" and not WIKIDATA.is_file():
        return None
    part = out.with_suffix(f".{os.getpid()}")
    part.write_bytes(records_json() if name == "json-x16" else WIKIDATA.read_bytes() * 4)
    if sha256(part) != want:
        sys.exit(f"arms.py: {name} digest mismatch")
    os.replace(part, out)
    return out


def build(name: str, cache: Path) -> None:
    """Build the arm `name` from its pinned commit, once."""
    source, layout = name.split("-")
    commit = SOURCES[source]
    if subprocess.run(
        ["git", "cat-file", "-e", f"{commit}^{{commit}}"], cwd=ROOT, stderr=subprocess.DEVNULL
    ).returncode:
        subprocess.run(
            ["git", "fetch", "-q", "--no-tags", "--depth=1", "origin", commit], cwd=ROOT, check=True
        )
    compiler = subprocess.run(
        ["rustc", "-vV"], cwd=ROOT, check=True, capture_output=True, text=True
    ).stdout
    if compiler.splitlines()[0] != COMPILER:
        sys.exit(f"arms.py: unexpected compiler {compiler.splitlines()[0]!r}")
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR", "CARGO_ENCODED_RUSTFLAGS")
    }
    env["RUSTFLAGS"] = JCC32 if layout == "J" else ""
    home = cache / name
    stamp = home / "built"
    made_from = "\n".join([commit, env["RUSTFLAGS"], compiler])

    def stamped() -> str:
        return made_from + sha256(home / "ab")

    if stamp.is_file() and (home / "ab").is_file() and stamp.read_text() == stamped():
        return
    home.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as work:
        tree, target = Path(work) / "source", Path(work) / "target"
        tree.mkdir()
        archive = subprocess.run(
            ["git", "archive", commit, "--", *TREE], cwd=ROOT, check=True, stdout=subprocess.PIPE
        )
        subprocess.run(["tar", "-x", "-C", tree], input=archive.stdout, check=True)
        subprocess.run(
            [
                "cargo",
                "build",
                "--quiet",
                "--release",
                "--locked",
                "--target-dir",
                str(target),
                "--example",
                "ab",
            ],
            cwd=tree,
            env=env,
            check=True,
        )
        shutil.copy2(target / "release/examples/ab", home / "ab")
    stamp.write_text(stamped())


def verify_hashes(ab_bin: Path, cache: Path) -> None:
    """Every input that is here decodes to its registered output; score.py checks every timed run."""
    for name, (path, want_hash) in INPUTS.items():
        p = made(name, cache) if path is None else path
        if p is None or not p.is_file():
            continue
        cmd = [str(ab_bin), "child", "mibz2-inmem-lent", "10", str(p)]
        out = subprocess.check_output(cmd, text=True)
        rec = json.loads(out.strip().splitlines()[-1])
        if rec.get("err"):
            sys.exit(f"arms.py: {ab_bin} failed on {name}: {rec['err']}")
        if want_hash is not None and rec.get("hash") != want_hash:
            sys.exit(f"arms.py: {ab_bin} hash mismatch on {name}: {rec.get('hash')} != {want_hash}")


if __name__ == "__main__":
    name, cache = sys.argv[1], Path(sys.argv[2])
    build(name, cache)
    verify_hashes(cache / name / "ab", cache)
