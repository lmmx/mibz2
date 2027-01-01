#!/usr/bin/env python3
"""Build pinned baseline/candidate ab binaries in D and JCC32 layouts for bench-high-expansion-i9."""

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
STOCK = "f08bbb9ce5a356815563b69ca782af39efb44417"
CAND = "6c064c53e9acb8b02f593a27d616263d410666b3"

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

# Checked-in & canonical corpora with exact expected ab blake3-64 hashes.
INPUTS = {
    "wikidata": (WIKIDATA, "a8830caee5c511a6"),
    "text": (
        ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
        "fc777964fd9417b8",
    ),
    "runs": (
        ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
        "2327458fba6bc7db",
    ),
    "pattern-gen": (HERE / "pattern-gen.bz2", "7a63ce698ad422c9"),
    "text-256k": (HERE / "text-256k.bz2", "1d2b3885706da3af"),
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


def verify_hashes(ab_bin: Path) -> None:
    """Every input that is here decodes to its registered output; score.py checks every timed run."""
    for name, (path, want) in INPUTS.items():
        if not path.is_file():
            continue
        for arm in ("mibz2-whole", "mibz2"):
            out = subprocess.check_output([str(ab_bin), "child", arm, "10", str(path)], text=True)
            rec = json.loads(out.strip().splitlines()[-1])
            if rec.get("err") or rec.get("hash") != want:
                sys.exit(f"arms.py: {ab_bin} {arm} on {name}: {rec.get('err')} {rec.get('hash')}")


if __name__ == "__main__":
    name, cache = sys.argv[1], Path(sys.argv[2])
    build(name, cache)
    verify_hashes(cache / name / "ab")
