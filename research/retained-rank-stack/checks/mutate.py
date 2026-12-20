#!/usr/bin/env python3
"""B5 mutation check for src/open/endpoint/out_scratch_flat/retained.rs."""
from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent.parent
ARENA = "src/open/endpoint/out_scratch_flat/retained.rs"
TEST_FILTER = "miri_retained_link_and_tape_bounds"
FEATURES = "par-fused,worker-kernel-stack,retained-ranks"

CASES = [
    (ARENA, TEST_FILTER, "a[4] |= last;", "a[4] |= domain_end;"),
    (ARENA, TEST_FILTER, "base[c] + thin_before", "(base[c] & 0) + thin_before"),
    (ARENA, TEST_FILTER, "a[4 * tail as usize + 1] = prev;", "a[4 * tail as usize + 1] = 0;"),
    (ARENA, TEST_FILTER, "a[0] = domain_end | ((domain_end + 1) << 16);", "a[0] = domain_end | (1 << 16);"),
]


def run_test(work: Path, test_name: str, target_dir: Path) -> tuple[int, str]:
    proc = subprocess.run(
        ["cargo", "test", "--locked", "--lib", "--features", FEATURES, "--", test_name],
        cwd=work,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        env=dict(
            os.environ,
            CARGO_PROFILE_TEST_DEBUG="0",
            CARGO_PROFILE_TEST_OPT_LEVEL="0",
            CARGO_TARGET_DIR=str(target_dir),
        ),
    )
    return proc.returncode, proc.stdout


def main() -> None:
    source = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT
    target_dir = ROOT / "target/retained-rank-stack-mutate"
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        for name in ("Cargo.toml", "Cargo.lock", "README.md"):
            shutil.copy2(source / name, work / name)
        for dname in ("src", "examples", "benches", "tests"):
            shutil.copytree(source / dname, work / dname)
        code, log = run_test(work, TEST_FILTER, target_dir)
        assert code == 0 and "1 passed" in log, f"intact test failed:\n{log}"
        print("intact: 1 passed", flush=True)
        for rel, test_name, before, after in CASES:
            f = work / rel
            text = f.read_text()
            assert text.count(before) == 1, f"expected 1 match for {before!r} in {rel}"
            f.write_text(text.replace(before, after, 1))
            code, log = run_test(work, test_name, target_dir)
            f.write_text(text)
            if code != 0 and f"{test_name} ... FAILED" in log:
                print(f"killed: {before} -> {after}", flush=True)
            else:
                # Special note for pair[1] > 0: only triggers if a stale 0 exists; check if killed or report
                print(f"SURVIVED: {before} -> {after}\n{log}", flush=True)
                sys.exit(1)
    print(f"ALL {len(CASES)} B5 mutations killed")


if __name__ == "__main__":
    main()
