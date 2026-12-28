"""Each fault must build, then fail its named test. Work in a disposable copy."""
from pathlib import Path
import shutil
import subprocess
import sys

source, work = map(Path, sys.argv[1:])
shutil.copytree(source, work, ignore=shutil.ignore_patterns("target"))
tests = [
    ("dense.rs", "words >= Self::strip_words(max_len)", "words + 1 >= Self::strip_words(max_len)",
     "strips_must_fit_before_speculation"),
    ("dense.rs", "grow_queues || grow_strips", "grow_queues",
     "strips_must_fit_before_speculation"),
    ("head.rs", "if out.capacity() < room(groups) {", "if out.capacity() + 24 < room(groups) {",
     "maximum_claim_after_shipped_reader"),
]
cargo = ["cargo", "test", "--locked", "--offline", "--lib"]
for file, before, after, name in tests:
    path = work / "src/joined" / file
    clean = path.read_text()
    assert clean.count(before) == (2 if file == "head.rs" else 1)
    try:
        path.write_text(clean.replace(before, after, 1))
        subprocess.run([*cargo, "--no-run"], cwd=work, check=True)
        run = subprocess.run([*cargo, name], cwd=work, capture_output=True, text=True)
        if run.returncode == 0 or f"::{name} ... FAILED" not in run.stdout:
            raise SystemExit(run.stdout + run.stderr)
        print(f"{after} caught by {name}", flush=True)
    finally:
        path.write_text(clean)
