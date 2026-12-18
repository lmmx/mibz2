"""Build one 0.5.30 reader, using the immutable probe sources."""

import argparse
import hashlib
import os
import runpy
import subprocess as sp
import tempfile
from pathlib import Path

from stage import BASE, ROOT, D, git, replace
from stage import PD as DP

LF = "6672431cec8cfab90df8cbe67ec9a8d4b002f10a"
LP = "research/composition-probes/lf-stop-distance"
R = "3949c3e2b9e6b366e2dc81356873011e03c73bb4"
RP = "research/composition-probes/recency-buckets"
ARMS = (
    "stock",
    "recency",
    "dates",
    "dates-lf",
    "dated16",
    "group",
    "group-lf",
    "fused",
)


def previous(name):
    return git("show", f"{R}:{RP}/{name}").decode()


def default_variant(dest, variant):
    # The original builder already checks the X86 kernels, instrumentation
    # patches and helper identities. Upgrade only the release versions.
    s = git("show", f"{D}:{DP}/build.py").decode()
    s = replace(s, "from stage import ROOT, R, previous", "")
    with tempfile.TemporaryDirectory() as tmp:
        script = Path(tmp) / "build.py"
        script.write_text(s)
        (Path(tmp) / "checks.rs").write_bytes(git("show", f"{D}:{DP}/checks.rs"))
        fn = runpy.run_path(
            str(script), init_globals={"ROOT": ROOT, "R": R, "previous": previous}
        )["build"]
        fn(dest.parent, variant)
    if variant != dest.name:
        (dest.parent / variant).rename(dest)
    git(
        "diff",
        "--quiet",
        LF,
        BASE,
        "--",
        "src",
        "examples",
        "rust-toolchain.toml",
        "tests",
        "benches",
    )
    for name in ("Cargo.toml", "Cargo.lock"):
        src = dest / name
        want = git("show", BASE + ":" + name)
        assert (
            src.read_bytes().replace(b'version = "0.5.29"', b'version = "0.5.30"')
            == want
        )
        src.write_bytes(want)


def build(base, arm, compile):
    base = base.resolve()
    assert base.is_relative_to(ROOT / "target") and __debug__
    assert not os.getenv("RUSTFLAGS") and not os.getenv("CARGO_TARGET_DIR")
    dest = base / arm
    if dest.exists():
        raise ValueError("use a fresh arm directory")
    base.mkdir(parents=True, exist_ok=True)
    variant = {
        "dated16": "stock",
        "fused": "stock",
        "group": "dates",
        "group-lf": "dates-lf",
    }.get(arm, arm)
    with tempfile.TemporaryDirectory(dir=base) as d:
        default_variant(Path(d) / arm, variant)
        (Path(d) / arm).rename(dest)
    if arm in ARMS[4:]:
        from overlay import install

        install(dest, arm)
    if compile:
        sp.run(
            ["cargo", "build", "--offline", "--locked", "--release", "--example", "ab"],
            cwd=dest,
            check=True,
        )
        print(
            arm,
            hashlib.sha256(
                (dest / "target/release/examples/ab").read_bytes()
            ).hexdigest(),
        )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("base", type=Path)
    p.add_argument("arm", choices=ARMS)
    p.add_argument("--build", action="store_true")
    opt = p.parse_args()
    build(opt.base, opt.arm, opt.build)
