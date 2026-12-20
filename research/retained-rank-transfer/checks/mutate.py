"""Exercise specific pre-elimination assertions on four one-line mutations."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

front = "src/runs/split16/retained.rs"
arena = "src/open/endpoint/out_scratch_flat/retained.rs"
primary = "miri_retained_primary_and_retry"
links = "miri_retained_link_and_tape_bounds"
features = "par-fused,worker-kernel-stack,retained-ranks"
cases = [
    (front, primary, "thin_cnt[c as usize] += 1;", "thin_cnt[c as usize] += 0;"),
    (front, primary, "later.wb & 255 == c", "later.wb & 255 != c"),
    (arena, links, "a[4] |= last;", "a[4] |= domain_end;"),
    (arena, links, "base[c] + r.thin_before", "(base[c] & 0) + r.thin_before"),
]


def run(root, test):
    proc = subprocess.run(
        ["cargo", "test", "--locked", "--lib", "--features", features, "--", test],
        cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        env=dict(os.environ, CARGO_PROFILE_TEST_DEBUG="0",
                 CARGO_PROFILE_TEST_OPT_LEVEL="0", CARGO_TARGET_DIR=str(root / "target")),
    )
    return proc.returncode, proc.stdout


source = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    for name in ("Cargo.toml", "Cargo.lock", "README.md"):
        shutil.copy(source / name, work / name)
    for directory in ("src", "examples", "benches", "tests"):
        shutil.copytree(source / directory, work / directory)
    code, log = run(work, "miri_retained_")
    assert code == 0 and "2 passed" in log, log
    print("intact: 2 passed", flush=True)
    for name, test, before, after in cases:
        f = work / name
        text = f.read_text()
        assert text.count(before) == 1
        f.write_text(text.replace(before, after))
        code, log = run(work, test)
        f.write_text(text)
        assert code != 0 and f"{test} ... FAILED" in log, log
        assert "assertion" in log and "1 failed" in log, log
        print(f"killed: {before} -> {after} by {test}", flush=True)
