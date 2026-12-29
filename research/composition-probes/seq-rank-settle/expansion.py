"""Single-process control for excess resident pages in the old handoff."""

from pathlib import Path
import os
import subprocess
import sys

out, corpus = map(Path, sys.argv[1:])
os.sched_setaffinity(0, {4})
print("layout\tround\tpeak_kib\tminflt")
for layout in ("default", "jcc"):
    for i in range(5):
        with subprocess.Popen(
            [
                out / f"screen-{layout}" / "release/examples/seqprobe",
                corpus / "onebyte.bz2",
                "read",
                "0",
                "3",
            ],
            stdout=subprocess.DEVNULL,
        ) as p:
            _, status, u = os.wait4(p.pid, 0)
            p.returncode = os.waitstatus_to_exitcode(status)
            assert p.returncode == 0
        print(layout, i, u.ru_maxrss, u.ru_minflt, sep="\t")
