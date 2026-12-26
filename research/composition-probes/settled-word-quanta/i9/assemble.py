"""Stage the unmodified whole-output harness over an exact archived decoder."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import direct  # noqa: E402
from lab import CARGO_FILES, FLAGS, RUST, digest, read, unpack  # noqa: E402
from lab import REPO as REPO  # noqa: E402
from stage import AOT  # noqa: E402

BASE = direct.NOW
SOURCE = "21260f95e33cbd7d04df306f2e98df055cf148c9"
NAMES = ("plain", "matched", "trial")


def tree_hash(src):
    h = hashlib.sha256()
    for name in (
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        "src",
        "examples",
        "benches",
        ".cargo",
        "README.md",
    ):
        p = src / name
        for f in sorted(p.rglob("*")) if p.is_dir() else [p]:
            if f.is_file():
                h.update(f.relative_to(src).as_posix().encode() + b"\x00")
                h.update(bytes.fromhex(digest(f)))
    return h.hexdigest()


def env(layout, arm):
    flags = FLAGS[layout]
    if arm != "plain":
        flags = (flags + " " + AOT).strip()
    exclude = (
        "RUSTC_WRAPPER",
        "RUSTC_WORKSPACE_WRAPPER",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET_DIR",
        "CARGO_BUILD_RUSTFLAGS",
    )
    e = {
        k: v
        for k, v in os.environ.items()
        if k not in exclude
        and not k.startswith("CARGO_PROFILE_RELEASE_")
        and not k.endswith("_RUSTFLAGS")
    }
    e["RUSTFLAGS"] = flags
    return e


def ready(root, layout, arm, design):
    src = root / "source"
    if src.exists():
        raise ValueError(f"stage already exists: {src}")
    if read("git", "rev-parse", BASE + ":src") != SOURCE:
        raise ValueError("wrong base tree")
    unpack(src, BASE, *CARGO_FILES)
    harness = src / "examples/ab.rs"
    expected = read("git", "rev-parse", BASE + ":examples/ab.rs")
    if arm == "matched":
        direct.patch(src, "control")
    elif arm == "trial":
        direct.patch(src, design)
    elif arm != "plain":
        raise ValueError(arm)
    if read("git", "hash-object", str(harness)) != expected:
        raise ValueError("changed ab harness")
    if arm != "plain" and digest(src / "Cargo.lock") != digest(HERE / "Cargo.lock"):
        raise ValueError("paired lock mismatch")
    e = env(layout, arm)
    version = subprocess.check_output(["rustc", "-Vv"], cwd=src, env=e, text=True)
    if "commit-hash: " + RUST not in version:
        raise ValueError(version)
    meta = dict(
        layout=layout,
        arm=arm,
        base=BASE,
        source=tree_hash(src),
        rustc=RUST,
        flags=e["RUSTFLAGS"],
        lock=digest(src / "Cargo.lock"),
        design=design if arm == "trial" else "stock",
        harness=expected,
    )
    (root / "config.json").write_text(json.dumps(meta, sort_keys=True) + "\n")
    return src, e, meta


def compile_ab(root, layout, arm, design):
    src, e, meta = ready(root, layout, arm, design)
    build = root / "build"
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "--example", "ab", "--target-dir", str(build)],
        cwd=src,
        env=e,
        check=True,
        stdout=sys.stderr,
    )
    if tree_hash(src) != meta["source"]:
        raise ValueError("staged code changed")
    exe = root / "ab"
    shutil.copy2(build / "release/examples/ab", exe)
    check = subprocess.check_output([exe, "validate", "--arms", "mibz2-whole"], cwd=src, env=e)
    if check != b"ab validate/1 parallel\n":
        raise ValueError(check)
    meta["executable"] = digest(exe)
    (root / "build.json").write_text(json.dumps(meta, sort_keys=True) + "\n")
    return exe, meta


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("arm", choices=NAMES)
    p.add_argument("layout", choices=FLAGS)
    p.add_argument("--design", choices=direct.ARMS, required=True)
    p.add_argument("--stage-only", action="store_true")
    args = p.parse_args()
    dest = args.root.resolve()
    fn = ready if args.stage_only else compile_ab
    print(json.dumps(fn(dest, args.layout, args.arm, args.design)[-1], sort_keys=True))
