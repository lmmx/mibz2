#!/usr/bin/env python3
"""Build pinned baseline/candidate ab binaries in D and JCC32 layouts for bench-safe-runs-i9."""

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
CAND = "120bfaf4766a289e3e213008d0d0fbefe4101460"

KERNELS = ("%ymm", "vpshufb", "pclmul", "pext", "vpmovmskb", "shlx")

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
        ROOT / "research/composition-probes/forward-slot4-parity-rescue-i9/corpora/text.bz2",
        "8cb1062a73036501",
    ),
    "runs": (
        ROOT / "research/composition-probes/forward-slot4-parity-rescue-i9/corpora/runs.bz2",
        "be4a032f8c306f41",
    ),
    "pattern": (
        ROOT / "research/composition-probes/forward-slot4-parity-rescue-i9/corpora/pattern.bz2",
        "f83ded83d55cc011",
    ),
    "pattern-gen": (HERE / "pattern-gen.bz2", "7a63ce698ad422c9"),
    "runs4k": (HERE / "runs4k.bz2", "202916946b671bd7"),
    "short63": (HERE / "short63.bz2", "adfdf0cb5a06c280"),
    "records": (ROOT / "research/pooled-division/corpora/records.bz2", "077c6c54f38afda7"),
    "random": (ROOT / "research/pooled-division/corpora/random.bz2", "bb2c86aa2b3fdab2"),
    "onebyte": (HERE / "onebyte.bz2", "263ce790704607c5"),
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
        for threads in ("1", "4", "10"):
            cmd = [str(ab_bin), "child", "mibz2", threads, str(path)]
            rec = json.loads(subprocess.check_output(cmd, text=True).strip().splitlines()[-1])
            if rec.get("err") or rec.get("hash") != want:
                sys.exit(f"arms.py: {ab_bin} on {name}: {rec.get('err')} {rec.get('hash')}")


def kernels(ab_bin: Path) -> dict[str, int]:
    """How often each vector instruction occurs in the binary."""
    code = subprocess.check_output(["objdump", "-d", "--no-show-raw-insn", str(ab_bin)], text=True)
    return {what: code.count(what) for what in KERNELS}


def verify_kernels(name: str, cache: Path) -> None:
    """The arm has the vector kernels of 0.5.42, built here in the same layout.

    The candidate changes no kernel, so a count off by more than 2% means that an arm lost a
    target feature (PERFORMANCE-POLICY.md section 1, machine-code parity). Counts depend on the
    machine that builds (a CI runner has 6255 of %ymm where a VM has 4973, in 0.5.42 itself), so
    they are compared within one machine, never with a table.
    """
    stock = f"stock-{name.split('-')[1]}"
    build(stock, cache)
    wants, gots = kernels(cache / stock / "ab"), kernels(cache / name / "ab")
    for what, want in wants.items():
        got = gots[what]
        print(f"{name}: {what} {got}, 0.5.42 {want}", file=sys.stderr)
        if not want or abs(got - want) > 0.02 * want:
            sys.exit(f"arms.py: {name} has {got} of {what}, 0.5.42 has {want}")


if __name__ == "__main__":
    name, cache = sys.argv[1], Path(sys.argv[2])
    build(name, cache)
    verify_kernels(name, cache)
    verify_hashes(cache / name / "ab")
