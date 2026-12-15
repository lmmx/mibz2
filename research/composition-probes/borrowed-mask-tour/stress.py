"""Run the stock randomized whole-assembly tests under both admission modes.

Build only the disposable copy. The tests fix one policy at process start.
No change to an already timed library or its staged source.
"""

import os
import shutil
import subprocess
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
root = here.parents[2]
target = root / "target/borrowed-mask-tour"
full = sys.argv[1:] == ["--dispatch"]
assert full or len(sys.argv) == 1
folder = target / ("dispatch-tests" if full else "schedule-tests")
folder.mkdir(exist_ok=True)
for name in ("Cargo.toml", "Cargo.lock"):
    shutil.copyfile(root / name, folder / name)
for name in ("examples", "benches", "tests"):
    if (root / name).is_dir() and not (folder / name).exists():
        (folder / name).symlink_to(root / name, target_is_directory=True)
src = folder / "src"
shutil.copytree(
    target / ("dispatch/src" if full else "dispatchassist/src"), src, dirs_exist_ok=True
)
tests = src / "pooled/parallel_copy/tests.rs"
tests.parent.mkdir(exist_ok=True)
shutil.copyfile(here.parent / "whole-pool-parallel-copy/tests.rs", tests)
if full:
    with tests.open("a") as f:
        print((here / "admission.rs").read_text(), file=f)
    subprocess.run(
        [
            "cargo",
            "test",
            "--locked",
            "--lib",
            "--features",
            "pooled-division",
            "--",
            "--test-threads=2",
        ],
        cwd=folder,
        check=True,
    )
    sys.exit(0)
whole = src / "whole.rs"
code = whole.read_text()
read = "let help = crate::HELP.load(std::sync::atomic::Ordering::Relaxed);"
assert code.count(read) == 1
whole.write_text(
    code.replace(
        read, 'let help: usize = std::env::var("TEST_HELP").unwrap().parse().unwrap();'
    )
)
for mode in ("1", "2"):
    print("TEST_HELP", mode, flush=True)
    subprocess.run(
        [
            "cargo",
            "test",
            "--locked",
            "--lib",
            "--features",
            "pooled-division",
            "--",
            "--test-threads=1",
            "whole::b5",
            "pooled::parallel_copy::tests",
        ],
        env=dict(os.environ, TEST_HELP=mode),
        cwd=folder,
        check=True,
    )
