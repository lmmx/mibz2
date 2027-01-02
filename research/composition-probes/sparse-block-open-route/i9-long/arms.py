#!/usr/bin/env python3
"""Build pinned baseline/candidate ab binaries for bench-sparse-open-long-i9.

Every build gets the same one change to its harness, never to the library: with `AB_PAUSE_MS` set,
`drain` in examples/ab.rs sleeps that long after each read."""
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
STOCK = "93c87c84ec47616de57c64871d386157f8a5eba7"
CAND = "4442650caae1b53442e2e1899d1f19dc51461a7a"

SOURCES = {
    "stock": STOCK,
    "cand": CAND,
}
TREE = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md", "src", "examples", "tests", "benches"]
PAUSE = [
    (
        "            Ok(n) => h.update(&buf[..n]),\n            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}\n",
        "            Ok(n) => {\n                h.update(&buf[..n]);\n                if let Some(d) = pause {\n                    std::thread::sleep(d);\n                }\n            }\n            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}\n",
    ),
    (
        "    let mut buf = vec![0u8; read_buf(std::env::var(\"AB_READ_BUF\").ok().as_deref())];\n",
        "    let mut buf = vec![0u8; read_buf(std::env::var(\"AB_READ_BUF\").ok().as_deref())];\n    let pause = std::env::var(\"AB_PAUSE_MS\").ok().map(|v| std::time::Duration::from_millis(v.parse().unwrap()));\n",
    ),
]
WIKIDATA = ROOT / "corpora/wikidata.bz2"
SHIP = ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora"
DIVISION = ROOT / "research/pooled-division/corpora"

# name: (file repeated, times, SHA-256 of the result, ab's hash of its output)
INPUTS = {
    "wikidata-x4": (WIKIDATA, 4, "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e", "0bb184f44d120804"),
    "text-x100": (SHIP / "text.bz2", 100, "346df0648b99d5633e081cfa4e1cf40014bcba9c43a7a2ccfd91a81a50b00c36", "7189320184c91dfe"),
    "text-x400": (SHIP / "text.bz2", 400, "f661cdb97fc54ccb23dd7b75a577596d8f7bfeabdd7f35d8a86168b0eee64717", "b4976ea0b8b39b1e"),
    "records-x100": (DIVISION / "records.bz2", 100, "6c381ec77ecaf709d7689b4f723405b2473927a09f4135af03cfe8b07e8b0997", "d5f0f0e8c13f0017"),
    "records-x200": (DIVISION / "records.bz2", 200, "9e4910d38e94a7a64d2cd03ee00657c8699f3e19f081a6154d639f3743849295", "5b657587af1db00b"),
    "random-x100": (DIVISION / "random.bz2", 100, "3af7b0d18aba798812327a26bfb0605d283bc3e63add83347b0d782709e9dd1b", "47609962403fe347"),
    "random-x200": (DIVISION / "random.bz2", 200, "df453ab6a810cb3cae1681b58a1c410da9d3daa19ac12ebbedbca112b339b4fe", "4439b86ccb18f405"),
}


def sha256(path: Path) -> str:
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def made(name: str, cache: Path) -> Path | None:
    """The input `name`, its file `times` over: bzip2 streams joined are one input."""
    source, times, want, _ = INPUTS[name]
    out = cache / f"{name}.bz2"
    if out.is_file() and sha256(out) == want:
        return out
    if not source.is_file():
        return None
    part = out.with_suffix(f".{os.getpid()}")
    part.write_bytes(source.read_bytes() * times)
    if sha256(part) != want:
        sys.exit(f"arms.py: {source} is not the registered file")
    os.replace(part, out)
    return out


def patch(tree: Path) -> None:
    ab = tree / "examples/ab.rs"
    text = ab.read_text()
    for old, new in PAUSE:
        if text.count(old) != 1:
            sys.exit("arms.py: examples/ab.rs is not the harness this change was written for")
        text = text.replace(old, new)
    ab.write_text(text)


def build(name: str, cache: Path) -> None:
    source, layout = name.split("-")
    commit = SOURCES[source]
    if subprocess.run(["git", "cat-file", "-e", f"{commit}^{{commit}}"], cwd=ROOT, stderr=subprocess.DEVNULL).returncode:
        subprocess.run(["git", "fetch", "-q", "--no-tags", "--depth=1", "origin", commit], cwd=ROOT, check=True)
    compiler = subprocess.run(["rustc", "-vV"], cwd=ROOT, check=True, capture_output=True, text=True).stdout
    if compiler.splitlines()[0] != COMPILER:
        sys.exit(f"arms.py: unexpected compiler {compiler.splitlines()[0]!r}")
    env = {k: v for k, v in os.environ.items() if k not in ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR", "CARGO_ENCODED_RUSTFLAGS")}
    env["RUSTFLAGS"] = JCC32 if layout == "J" else ""
    home = cache / name
    stamp = home / "built"
    made_from = "\n".join([commit, env["RUSTFLAGS"], compiler, repr(PAUSE)])

    def stamped() -> str:
        return made_from + sha256(home / "ab")

    if stamp.is_file() and (home / "ab").is_file() and stamp.read_text() == stamped():
        return
    home.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as work:
        tree, target = Path(work) / "source", Path(work) / "target"
        tree.mkdir()
        archive = subprocess.run(["git", "archive", commit, "--", *TREE], cwd=ROOT, check=True, stdout=subprocess.PIPE)
        subprocess.run(["tar", "-x", "-C", tree], input=archive.stdout, check=True)
        patch(tree)
        subprocess.run(
            ["cargo", "build", "--quiet", "--release", "--locked", "--target-dir", str(target), "--example", "ab"],
            cwd=tree,
            env=env,
            check=True,
        )
        shutil.copy2(target / "release/examples/ab", home / "ab")
    stamp.write_text(stamped())


def verify_hashes(ab_bin: Path, cache: Path) -> None:
    """Every input that is here decodes to its registered output; score.py checks every timed run."""
    for name, (_, _, _, want_hash) in INPUTS.items():
        p = made(name, cache)
        if p is None:
            continue
        out = subprocess.check_output([str(ab_bin), "child", "mibz2", "10", str(p)], text=True)
        rec = json.loads(out.strip().splitlines()[-1])
        if rec.get("err") or rec.get("hash") != want_hash:
            sys.exit(f"arms.py: {ab_bin} on {name}: {rec.get('err')!r}, {rec.get('hash')} != {want_hash}")


if __name__ == "__main__":
    name, cache = sys.argv[1], Path(sys.argv[2])
    build(name, cache)
    verify_hashes(cache / name / "ab", cache)
