"""Cross the certified scanner with the strongest two-byte LF reader."""

import argparse
import hashlib
import os
import subprocess as sp
import sys
import tempfile
from pathlib import Path

from stage import BASE, ROOT, overlay

CARRY = "700a948305ea1afbc7ba16538bb327d17e0b2cd6"
STUDY = "research/composition-probes/deferred-lf-origin"
ROLES = ("stock", "mask", "fused", "both")


def git(*args):
    return sp.check_output(["git", *args], cwd=ROOT)


def build(base, role, compile=False):
    assert __debug__ and not any(
        os.getenv(k) for k in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR")
    )
    baseline = "fused" if role in ("fused", "both") else "stock"
    base = base.resolve()
    assert (ROOT / "target").resolve() in base.parents and role in ROLES
    dest = base / role
    dest.mkdir(parents=True)
    with tempfile.TemporaryDirectory(dir=base) as tmp:
        study = Path(tmp) / STUDY
        sp.run(
            ["tar", "-x", "-C", tmp],
            input=git("archive", CARRY, STUDY, "research/composition-probes/tiled-lf16"),
            check=True,
        )

        # Run the previous experiment's unmodified generator in isolation.
        def original(*args):
            return sp.check_output([sys.executable, "-B", "-c", *args], cwd=study).decode().strip()

        files = original("from transfer import FILES;print(*FILES)").split()
        git("diff", "--exit-code", CARRY, BASE, "--", *files)
        sp.run(["tar", "-x", "-C", dest], input=git("archive", BASE, *files), check=True)
        if baseline == "fused":
            original(
                "import sys,pathlib,overlay;overlay.install(pathlib.Path(sys.argv[1]),'fused')",
                dest,
            )

        def digest():
            return original(
                "import sys,pathlib,transfer;print(transfer.digest(pathlib.Path(sys.argv[1])))",
                dest,
            )

        expected = dict(s.split() for s in (study / "locked.sources").read_text().splitlines())
        assert digest() == expected[baseline]
        if role in ("mask", "both"):
            overlay(dest / "src", "mask")
        print("source", role, digest(), flush=True)
    if compile:
        sp.run(
            [
                "cargo",
                "build",
                "--offline",
                "--locked",
                "--release",
                "--example",
                "ab",
                "--jobs",
                "1",
            ],
            cwd=dest,
            check=True,
        )
        print(
            "binary",
            role,
            hashlib.sha256((dest / "target/release/examples/ab").read_bytes()).hexdigest(),
        )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("base", type=Path)
    p.add_argument("role", choices=ROLES)
    p.add_argument("--build", action="store_true")
    a = p.parse_args()
    build(a.base, a.role, a.build)
