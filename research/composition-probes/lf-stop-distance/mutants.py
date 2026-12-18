"""Reject five semantic errors in a fresh copy of the checked crate."""

import os
import subprocess as sp
import tempfile
from pathlib import Path

import transfer

CHANGES = {
    "anchor-step": ("count * Q - 1 - delta % Q", "count * Q - delta % Q"),
    "late-step": ("total - 1 - delta % Q", "total - delta % Q"),
    "slot-rank": ("e.live & (bit - 1)", "e.live & bit"),
    "resume": ("t[anchor(i)] = entry;", "t[anchor(i)] = entry ^ 1;"),
    "first-byte": ("out[at] = saved[id] as u8;", "out[at] = (saved[id] as u8) ^ 1;"),
}


def main():
    env = dict(os.environ, CARGO_PROFILE_TEST_OPT_LEVEL="0")
    target = transfer.ROOT / "target"
    target.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target) as temp:
        folder = Path(temp) / "staged"
        transfer.stage(folder, "distance")
        source = folder / "src/bwt/stop.rs"
        original = source.read_text()
        for name, (before, after) in {"clean": ("", ""), **CHANGES}.items():
            if before and original.count(before) != 1:
                raise ValueError("source changed")
            source.write_text(original.replace(before, after, 1))
            row = sp.run(
                [
                    "cargo",
                    "test",
                    "--locked",
                    "--lib",
                    "--",
                    "bwt::stop::checks::",
                    "--test-threads=1",
                ],
                check=False,
                capture_output=True,
                text=True,
                cwd=folder,
                env=env,
                timeout=150,
            )
            if name == "clean":
                if row.returncode or "5 passed" not in row.stdout:
                    raise ValueError(row.stderr[-500:] + row.stdout[-500:])
                print("unchanged passed", flush=True)
            else:
                failures = [
                    s
                    for s in row.stdout.splitlines()
                    if s.startswith("test bwt::stop::checks::") and s.endswith("FAILED")
                ]
                if row.returncode != 101 or not failures:
                    raise ValueError(name + row.stderr[-500:] + row.stdout[-500:])
                print(name, len(failures), failures[0], flush=True)


if __name__ == "__main__":
    main()
