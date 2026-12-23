"""Falsify four independent obligations before exercising the AVX2 receiver."""

from pathlib import Path
import os
import shutil
import subprocess
import sys
import tempfile

FEATURES = "par-fused,worker-kernel-stack,width-queue"
CASES = [
    (
        "width_exact_and_coincident_fences",
        "hi | (c.ep as u32) << 16, take",
        "hi | (c.ep as u32) << 15, take",
    ),
    ("width_all_fill_tails", "fill::<4>(s, d, n - 4, t.hi);", "fill::<4>(s, d, 0, t.hi);"),
    ("width_capacity_and_reuse", "self.overflow = true;", "self.overflow = false;"),
    ("width_packing_refusal", "self.overflow || incompatible", "self.overflow && incompatible"),
]


def test(tree, name):
    """Only execute the safe scalar oracle and descriptor checks in a temporary tree."""
    p = subprocess.run(
        [
            "cargo",
            "test",
            "--locked",
            "--lib",
            "--features",
            FEATURES,
            "--",
            "open::flatq::width::tests::" + name,
        ],
        cwd=tree,
        env=dict(
            os.environ,
            CARGO_PROFILE_TEST_DEBUG="0",
            CARGO_PROFILE_TEST_OPT_LEVEL="0",
            CARGO_TARGET_DIR=str(tree / "target"),
        ),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    return p.returncode, p.stdout


def run(source):
    """Reject a mutation only if its specific test reported an assertion failure."""
    with tempfile.TemporaryDirectory() as directory:
        tree = Path(directory)
        for f in ("Cargo.toml", "Cargo.lock", "README.md", "rust-toolchain.toml"):
            shutil.copy(source / f, tree / f)
        for sub in ("src", "examples", "tests", "benches"):
            shutil.copytree(source / sub, tree / sub)
        assert subprocess.check_output(["rustc", "-V"], cwd=tree, text=True).startswith(
            "rustc 1.99.1 "
        )
        code, log = test(tree, "width_")
        assert code == 0 and "4 passed" in log, log[-1800:]
        print("intact, 4/4 passed", flush=True)
        f = tree / "src/open/flatq/width.rs"
        base = f.read_text()
        for name, orig, mut in CASES:
            assert base.count(orig) == 1
            f.write_text(base.replace(orig, mut))
            code, log = test(tree, name)
            f.write_text(base)
            assert code and f"{name} ... FAILED" in log and "assertion" in log, log[-1400:]
            print(f"{name} rejected {orig} → {mut}", flush=True)


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve())
