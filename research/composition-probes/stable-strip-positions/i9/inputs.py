"""Two source identities on the same default build, independent of git checkout depth."""
from pathlib import Path
import hashlib
import shutil
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parent))
import w1

BASE = "935239c7f9eabd1a01b87fd8a29988d78bde0fb6"
CANDIDATE = "914aa637fe72a28643597efaae003a0ea45612e7"
INPUTS = ["Cargo.toml","Cargo.lock","rust-toolchain.toml","README.md","src","examples","tests","benches"]


def copy_tree(directory, target):
    for name in INPUTS:
        p = directory / name
        if p.is_file():
            shutil.copyfile(p, target / name)
        else:
            shutil.copytree(p, target / name, symlinks=True)


def identity(directory):
    files = []
    for name in INPUTS:
        path = directory / name
        files.extend([path] if path.is_file() else path.rglob("*"))
    h = hashlib.sha256()
    for file in sorted(files):
        if file.is_symlink():
            raise ValueError(f"link in source snapshot: {file}")
        if file.is_dir():
            continue
        h.update(file.relative_to(directory).as_posix().encode() + b"\0")
        h.update(hashlib.sha256(file.read_bytes()).digest())
    return h.hexdigest()


def change(src, path, old, new):
    path = src / path
    text = path.read_text()
    if text.count(old) != 1:
        raise ValueError(f"transformation failed at {path}")
    path.write_text(text.replace(old, new))


def materialize(dst, ordered):
    if identity(ROOT) == STOCK:
        copy_tree(ROOT, dst)
    else:
        # A later live-row validator may carry a different current tree.
        # Only the registered base is admissible. Never accept local drift.
        import subprocess
        with subprocess.Popen(["git", "archive", BASE, "--", *INPUTS], cwd=ROOT,
                              stdout=subprocess.PIPE) as pack:
            subprocess.run(["tar","-x","-C",dst],stdin=pack.stdout,check=True)
            if pack.wait():
                raise ValueError("registered source tree unavailable")
    if identity(dst) != STOCK:
        raise ValueError(f"input set differs from {BASE}")
    if ordered:
        w1.apply(dst, change)
        if identity(dst) != ORDERED:
            raise ValueError(f"transformed inputs differ from {CANDIDATE}")


STOCK = "5f3f6f85f3f956ac1bb05f03fee34a8a53f3ee09f6de5164bf5d071a55604522"
ORDERED = "6da1189633b30cecdcb8d475f3686115c0c4bf9fcc08f4f78c6b09dcc0087554"
JCC = "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
COMPILER = "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
ARMS = ("base", "ordered", "base32", "ordered32")


def prepare(arm, work):
    import os
    import subprocess
    import tempfile

    if arm not in ARMS:
        raise ValueError(arm)
    env = os.environ.copy()
    for v in ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR", "CARGO_ENCODED_RUSTFLAGS"):
        env.pop(v, None)
    flags = JCC if arm.endswith("32") else ""
    env["RUSTFLAGS"] = flags
    compiler = subprocess.check_output(["rustc", "-vV"], cwd=ROOT, env=env, text=True)
    if compiler.splitlines()[0] != COMPILER:
        raise ValueError(compiler)
    ordered = arm.startswith("ordered")
    key = (ORDERED if ordered else STOCK) + "\n" + flags + "\n" + compiler
    work.mkdir(parents=True, exist_ok=True)
    build = work / "build"
    exe = build / "release/examples/ab"
    digest = work / "binary.sha256"
    manifest = work / "built"
    with tempfile.TemporaryDirectory(dir=work) as src:
        materialize(Path(src), ordered)
        if not manifest.exists() or manifest.read_text() != key:
            subprocess.run(["cargo", "build", "--locked", "--release", "--example", "ab",
                            "--target-dir", build], cwd=src, env=env, check=True, stdout=sys.stderr)
            digest.write_text(hashlib.sha256(exe.read_bytes()).hexdigest())
            manifest.write_text(key)
    if not os.access(exe, os.X_OK) or hashlib.sha256(exe.read_bytes()).hexdigest() != digest.read_text():
        raise ValueError(f"arm cache changed: {arm}")


if __name__ == "__main__":
    prepare(sys.argv[1], Path(sys.argv[2]).resolve())
