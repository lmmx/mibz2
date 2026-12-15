"""Stage one of four readers from the ready tree and verify the complete sources."""

import argparse
import hashlib
import subprocess as sp
from pathlib import Path

from overlay import install
from stage import HERE, ROOT, git

ROLES = ("stock", "dated16", "group-lf", "fused")
FILES = (
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "README.md",
    "src",
    "examples",
    "tests",
    "benches",
    "research/composition-probes/cycle-tape-emitter-i9/src",
)
SUPPORT = HERE / "support"


def digest(dest):
    h = hashlib.sha256()
    for f in sorted(dest.rglob("*")):
        if not f.is_file() or "target" in f.relative_to(dest).parts:
            continue
        path = f.relative_to(dest).as_posix()
        h.update(path.encode() + b"\0" + hashlib.sha256(f.read_bytes()).digest())
    return h.hexdigest()


def column(dest):
    # Reconstruct the ordinary chronological column and the distance walk
    # before applying exactly the same grouping as in the VM screen.
    sp.run(
        [
            "git",
            "apply",
            "--no-index",
            "--unidiff-zero",
            "--whitespace=error",
            str(SUPPORT / "column.patch"),
        ],
        cwd=dest,
        check=True,
    )
    src = dest / "src"
    for target, source in [
        ("bwt/stop.rs", "stop.rs"),
        ("bwt/stop/checks.rs", "checks.rs"),
        ("mtf/dates/checks.rs", "dated_checks.rs"),
    ]:
        path = src / target
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes((SUPPORT / source).read_bytes())
    (src / "mtf/dates.rs").write_bytes(
        (SUPPORT / "split.rs").read_bytes()
        + b"\n"
        + (SUPPORT / "prefer.rs").read_bytes()
    )


def stage(dest, role):
    if not __debug__ or role not in ROLES:
        raise ValueError("need assertions and one registered role")
    dest = dest.resolve()
    if (ROOT / "target").resolve() not in dest.parents:
        raise ValueError("use a fresh directory below target")
    dest.mkdir(parents=True)
    sp.run(["tar", "-x", "-C", dest], input=git("archive", "HEAD", *FILES), check=True)
    if role == "group-lf":
        column(dest)
    if role != "stock":
        install(dest, role)
    expect = dict(
        line.split() for line in (HERE / "locked.sources").read_text().splitlines()
    )
    found = digest(dest)
    if tuple(expect) != ROLES or found != expect[role]:
        raise ValueError(f"{role}: source differs from the VM build: {found}")
    print(role, found)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("dest", type=Path)
    p.add_argument("role", choices=ROLES)
    args = p.parse_args()
    stage(args.dest, args.role)
