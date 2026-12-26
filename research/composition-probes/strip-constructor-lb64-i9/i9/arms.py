"""Build one arm of the comparison and its two made inputs: `arms.py ARM CACHE` (README.md).

An arm is the source of BASE, plus one patch or none, as an ordinary default release build. The
layout J adds the branch-alignment flags. Sources, compiler and inputs are pinned by SHA-256; an
executable is reused only while its own digest and everything it was built from are unchanged.
"""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = "29ce1ebc829a26a770188988df7dc0b1af9ec30c"
COMPILER = "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
JCC32 = "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
# The files a build reads, and the digest of all of them in each arm (`identity`)
SOURCES = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md", "src", "examples", "tests", "benches"]
IDENTITY = {
    "stock": "c5e194c234dcd6c8fc5bcd3bb8795e424551d97367f2bc86e0c193a7fafbeb7d",
    "h81": "a9d4431c713cb57ef183522c495b1c55ecaa7b37f0bc776fba17e11a7f1a44e7",
    "b2v9": "7a47b36f5477a1104a903a87ddb8f1f1e1c8b0467e824c6cef281c9236df25db",
    "lb64": "35853c7b7e4d96eb3bb03e58d2abeb7ca62ec9c1455ec3627688c33ac968e31b",
}

WIKIDATA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
X4 = "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"
# h06: the 142 whole blocks inside the first 12 MiB of c06.bin, a window of the Wikidata dump of
# 14 December 2026 on the bench-data branch, as one stream
C06 = "21f17ee6f953542e4b5af5fb3642739f47c90245:prefix/wikidata-20261214/c06.bin"
C06_BYTES = 12_582_912
C06_FIRST_BIT, C06_BITS, C06_CRC = 147_976, 100_075_896, 0x84310FA9
H06 = "0b33ed223416946cc086ec44be91cea7acc9a8afa1aa119670ea6d884bc7ee69"


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def git(*argv):
    return subprocess.run(["git", *argv], cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout


def fetched(commit, ref):
    if subprocess.run(["git", "cat-file", "-e", f"{commit}^{{commit}}"], cwd=ROOT,
                      stderr=subprocess.DEVNULL).returncode:
        git("fetch", "-q", "--no-tags", "--depth=1", "origin", ref)


def identity(tree):
    h = hashlib.sha256()
    for path in sorted(p for name in SOURCES for p in [tree / name, *(tree / name).rglob("*")] if p.is_file()):
        h.update(path.relative_to(tree).as_posix().encode() + b"\0" + hashlib.sha256(path.read_bytes()).digest())
    return h.hexdigest()


def source(kind, tree):
    """The arm's source in `tree`: BASE from git, whatever this checkout holds, then the patch."""
    fetched(BASE, BASE)
    subprocess.run(["tar", "-x", "-C", tree], input=git("archive", BASE, "--", *SOURCES), check=True)
    if kind != "stock":
        subprocess.run(["git", "apply", "--whitespace=nowarn", HERE.parent / f"patches/{kind}.patch"],
                       cwd=tree, check=True, env={**os.environ, "GIT_CEILING_DIRECTORIES": str(tree.parent)})
    if identity(tree) != IDENTITY[kind]:
        sys.exit(f"arms.py: {kind} is {identity(tree)}, not the registered {IDENTITY[kind]}")


def build(arm, cache):
    kind, layout = arm.split("-")
    env = {k: v for k, v in os.environ.items()
           if k not in ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR", "CARGO_ENCODED_RUSTFLAGS")}
    env["RUSTFLAGS"] = JCC32 if layout == "J" else ""
    compiler = subprocess.run(["rustc", "-vV"], cwd=ROOT, check=True, capture_output=True, text=True).stdout
    if compiler.splitlines()[0] != COMPILER:
        sys.exit(f"arms.py: {compiler}")
    home = cache / arm
    exe, stamp = home / "ab", home / "built"
    made_from = "\n".join([IDENTITY[kind], env["RUSTFLAGS"], compiler])
    if stamp.is_file() and exe.is_file() and stamp.read_text() == made_from + sha256(exe.read_bytes()):
        return
    home.mkdir(parents=True, exist_ok=True)
    # Under /tmp the source lies outside this checkout, so its .git and target cannot be read
    with tempfile.TemporaryDirectory() as work:
        tree = Path(work) / "source"
        tree.mkdir()
        source(kind, tree)
        subprocess.run(["cargo", "build", "--quiet", "--release", "--locked", "--example", "ab",
                        "--target-dir", Path(work) / "target"], cwd=tree, env=env, check=True)
        shutil.copy2(Path(work) / "target/release/examples/ab", exe)
    stamp.write_text(made_from + sha256(exe.read_bytes()))


def joined():
    path = ROOT / "corpora/wikidata.bz2"
    if not path.is_file():
        # Only a check without the corpus gets here: the runner hashes it before any arm
        print("arms.py: no corpora/wikidata.bz2, so no wikidata-x4", file=sys.stderr)
        return None
    one = path.read_bytes()
    if sha256(one) != WIKIDATA:
        sys.exit("arms.py: corpora/wikidata.bz2 is not the registered corpus")
    return one * 4


def window():
    """The blocks' own bits after a new header, then the end marker and their combined CRC."""
    fetched(C06.split(":")[0], "bench-data")
    bits = int.from_bytes(git("cat-file", "blob", C06)[:C06_BYTES], "big")
    bits = (bits >> (8 * C06_BYTES - C06_FIRST_BIT - C06_BITS)) & ((1 << C06_BITS) - 1)
    size = 32 + C06_BITS + 80
    stream = (int.from_bytes(b"BZh9", "big") << (C06_BITS + 80)) | (bits << 80) | (0x177245385090 << 32) | C06_CRC
    pad = -size % 8
    return (stream << pad).to_bytes((size + pad) // 8, "big")


def inputs(cache):
    for name, want, make in (("wikidata-x4", X4, joined), ("wikidata-h06", H06, window)):
        out = cache / f"{name}.bz2"
        if out.is_file() and sha256(out.read_bytes()) == want:
            continue
        data = make()
        if data is None:
            continue
        if sha256(data) != want:
            sys.exit(f"arms.py: {name} is {sha256(data)}, not the registered {want}")
        part = out.with_suffix(f".{os.getpid()}")
        part.write_bytes(data)
        os.replace(part, out)


if __name__ == "__main__":
    build(sys.argv[1], Path(sys.argv[2]))
    inputs(Path(sys.argv[2]))
