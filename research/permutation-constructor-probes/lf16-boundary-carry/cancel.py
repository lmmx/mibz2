"""Distinguish committed stream results from speculative inversion on corrupt input."""

import hashlib
from pathlib import Path
import shutil
import subprocess as sp
import sys
import tempfile
from collections import Counter, defaultdict

from build import harness, once

root = Path(sys.argv[1]).resolve()
# Use a fresh untimed copy so that neither experimental binary is touched.
dest = root / "cancellation-joined"
shutil.copytree(root / "copy-carry-check", dest)
source = once(
    harness("errors.rs"),
    "        for t in [0, 4] {",
    """        for t in [0, 4] {
            eprintln!("BEGIN {file} {t}");""",
)
source = once(
    source,
    "attempts += 1;",
    """eprintln!("FAILED {done} {:?}", err.kind());
                        attempts += 1;""",
)
# Drop cancels. A feeder can still own an Arc. Join before attributing the
# next file, after the final observed result, strictly outside the timed code.
source = once(
    source,
    """                assert!(done < 30_000_000);
            }""",
    """                assert!(done < 30_000_000);
            }
            if let Some(dec) = r.parallel_decoder() {
                dec.join();
            }""",
)
(dest / "examples/observe.rs").write_text(source)
sp.run(
    [
        "cargo",
        "build",
        "--locked",
        "--release",
        "--example",
        "observe",
        "--target-dir",
        root / "observe-build",
    ],
    cwd=dest,
    check=True,
)
exe = root / "observe-build/release/examples/observe"
with tempfile.TemporaryDirectory(dir=root) as d:
    tmp = Path(d)
    sp.run([sys.executable, "-c", harness("corrupt.py"), tmp], check=True)
    files = sorted(tmp.glob("*.bz2"))
    assert len(files) == 150
    names = defaultdict(list)
    baseline = tmp / "base"
    with baseline.open("wb") as f:
        sp.run([root / "base-clock-errors", *files], check=True, stdout=f, stderr=sp.DEVNULL)
    for trial in range(5):
        replay = tmp / "trace"
        with replay.open("wb") as f:
            result = sp.run([exe, *files], check=True, stdout=f, stderr=sp.PIPE, text=True)
        sp.run(["cmp", baseline, replay], check=True)
        totals = Counter()
        for line in result.stderr.splitlines():
            if line.startswith("BEGIN "):
                _, path, worker = line.split()
                key = Path(path).name, worker
                names[key].append([[], []])
            elif line.startswith("OK "):
                names[key][-1][0].append(line)
                totals[worker] += 1
            else:
                assert line.startswith("FAILED ")
                names[key][-1][1].append(line)
        with replay.open("rb") as f:
            print(
                "trial",
                trial,
                "checked serial",
                totals["0"],
                "parallel",
                totals["4"],
                "transcript",
                hashlib.file_digest(f, "sha256").hexdigest(),
                flush=True,
            )
    for (file, worker), observations in names.items():
        assert len(observations) == 5
        assert all(a[1] == observations[0][1] for a in observations)
        keys = {tuple(sorted(x[0])) for x in observations}
        if len(keys) > 1:
            print(
                "variable",
                file,
                worker,
                [len(x[0]) for x in observations],
                observations[0][1],
                "calls",
                sorted(keys),
            )
            assert worker == "4" and observations[0][1]
