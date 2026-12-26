"""The builds and inputs of both comparisons (README.md): `arms.py BUILD CACHE`.

A build is one commit of this repository with `cell.rs` added as an example, in the default code
layout (D) or with 32-byte branch alignment (J). Everything but the source commit is the same.
Each build must reproduce every input's registered bytes through both APIs before it is timed.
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
COMPILER = "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
JCC32 = "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
STOCK = "d870a2a507eedc3171ce3de4f20aa15831b74179"
CAND = "0ba617824c503251e6487e805a7a14240048cdec"
V38 = "d89d109f5d5f2458df3f8b4fb45db764ed0a9d83"
RANK = "b607368cb83d9449b9428da01ed86b6e6b2c4481"
# source: (commit, cargo's feature flags)
SOURCES = {
    "stock": (STOCK, []),
    "cand": (CAND, []),
    "v38": (V38, []),
    "rank": (RANK, ["--no-default-features", "--features",
                    "par-fused,worker-kernel-stack,split-flatq,retained-ranks"]),
}
TREE = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md", "src", "examples", "tests", "benches"]
# #3789's own clock, as it ran (the `clock` arm)
CLOCK = ROOT / "research/retained-rank-transfer/clock.rs"
CLOCK_SHA = "9b8b7d4755f157be198f029e0732e7dc3f91b4e3d7156fe1644c05088796a962"

SETS = ROOT / "research"
WIKIDATA = ROOT / "corpora/wikidata.bz2"
X4 = "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"
# input: (file, SHA-256 of its decoded bytes by the system's bzip2)
INPUTS = {
    "wikidata-x4": (None, "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"),
    "wikidata": (WIKIDATA, "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"),
    "text": (SETS / "composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
             "39317a557a73c7e0975f8bafa2d8d44e06f0449320beba3ac2571519ed40e7a3"),
    "runs": (SETS / "composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
             "2be676d793cafc2918408aa9d31ab5b2bb0ef1541fd3ecdc2df7b084525e372b"),
    "pattern": (SETS / "composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2",
                "58438bbe291184d78a9c052610f46b9ecd812a5d838957e5036091604f9a358a"),
    "records": (SETS / "pooled-division/corpora/records.bz2",
                "4d327cd48eb4a27924eec8e0b9d4a8ae69cef5c85259d291bab2622e3a040bde"),
    "random": (SETS / "pooled-division/corpora/random.bz2",
               "03e70ce309610a2950595339a8d1f9cc7ceeb91c2300ea21c3ae12d8c3112d04"),
    "onebyte": (SETS / "composition-probes/middle-workers-open/onebyte.bz2",
                "7f4a285193573e707fcb6398222c00f044745cd2930e41d28d30da87d6ca183f"),
}


def sha256(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def joined(cache):
    """wikidata.bz2 four times over, written once; None without the (untracked) corpus."""
    out = cache / "wikidata-x4.bz2"
    if out.is_file() and sha256(out) == X4:
        return out
    if not WIKIDATA.is_file():
        if os.environ.get("CELL_DRY") != "1":
            sys.exit("arms.py: no corpora/wikidata.bz2")
        print("arms.py: no corpora/wikidata.bz2: Wikidata not checked", file=sys.stderr)
        return None
    part = out.with_suffix(f".{os.getpid()}")
    part.write_bytes(WIKIDATA.read_bytes() * 4)
    if sha256(part) != X4:
        sys.exit("arms.py: corpora/wikidata.bz2 is not the registered corpus")
    os.replace(part, out)
    return out


def build(name, cache):
    source, layout = name.split("-")
    commit, features = SOURCES[source]
    if sha256(CLOCK) != CLOCK_SHA:
        sys.exit("arms.py: research/retained-rank-transfer/clock.rs changed")
    if subprocess.run(["git", "cat-file", "-e", f"{commit}^{{commit}}"], cwd=ROOT,
                      stderr=subprocess.DEVNULL).returncode:
        subprocess.run(["git", "fetch", "-q", "--no-tags", "--depth=1", "origin", commit], cwd=ROOT, check=True)
    compiler = subprocess.run(["rustc", "-vV"], cwd=ROOT, check=True, capture_output=True, text=True).stdout
    if compiler.splitlines()[0] != COMPILER:
        sys.exit(f"arms.py: {compiler}")
    env = {k: v for k, v in os.environ.items() if k not in ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR",
                                                            "CARGO_ENCODED_RUSTFLAGS")}
    env["RUSTFLAGS"] = JCC32 if layout == "J" else ""
    home = cache / name
    stamp = home / "built"
    exes = ["ab", "cell"] + ["clock"] * (source == "rank")
    made_from = "\n".join([commit, *features, env["RUSTFLAGS"], sha256(HERE / "cell.rs"), compiler])

    def stamped():
        return made_from + "".join(sha256(home / e) for e in exes)

    if stamp.is_file() and all((home / e).is_file() for e in exes) and stamp.read_text() == stamped():
        return
    home.mkdir(parents=True, exist_ok=True)
    # Outside this checkout, so that nothing of its .cargo, .git or target can be read
    with tempfile.TemporaryDirectory() as work:
        tree, target = Path(work) / "source", Path(work) / "target"
        tree.mkdir()
        archive = subprocess.run(["git", "archive", commit, "--", *TREE], cwd=ROOT, check=True, stdout=subprocess.PIPE)
        subprocess.run(["tar", "-x", "-C", tree], input=archive.stdout, check=True)
        shutil.copy(HERE / "cell.rs", tree / "examples/cell.rs")
        if "clock" in exes:
            shutil.copy(CLOCK, tree / "examples/clock.rs")
        subprocess.run(["cargo", "build", "--quiet", "--release", "--locked", *features, "--target-dir", target,
                        *(a for e in exes for a in ("--example", e))], cwd=tree, env=env, check=True)
        for e in exes:
            shutil.copy2(target / "release/examples" / e, home / e)
    # (no stamp for a build whose bytes were not all checked, as in a dry run without the corpus)
    if identity(home / "cell", cache):
        stamp.write_text(stamped())


def identity(cell, cache):
    """Every byte of every input through both APIs, against bzip2's: apart from any clock.
    False if an input was not there to be checked."""
    # The pool on 9 workers wherever this runs; the timed cells take the public dispatch
    env = {**os.environ, "CELL_WORKERS": "9"}
    every = True
    for name, (path, want) in INPUTS.items():
        path = joined(cache) if path is None else path
        if path is None or not path.is_file():
            every = False
            continue
        for api in ("internal", "public"):
            with subprocess.Popen([cell, "bytes", api, "10", path], stdout=subprocess.PIPE, env=env) as p:
                got = hashlib.file_digest(p.stdout, "sha256").hexdigest()
            if p.returncode or got != want:
                sys.exit(f"arms.py: {cell} {api} {name}: {got}, not the registered {want}")
    return every


if __name__ == "__main__":
    build(sys.argv[1], Path(sys.argv[2]))
    joined(Path(sys.argv[2]))
