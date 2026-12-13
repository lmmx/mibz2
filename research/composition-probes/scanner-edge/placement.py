"""Check the two lab scanners via Linux system calls, on local test readers only."""

import bz2
from io import BytesIO
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
import tempfile


def field(stream):
    n, = struct.unpack("<Q", stream.read(8))
    part = stream.read(n)
    assert len(part) == n
    return part


def run(files, base, arm, workers, mask, deny):
    plain = bytes(range(256)) * 600
    data = bz2.compress(plain)
    case = files / "one"
    case.write_bytes(struct.pack("<I", len(data)) + data)
    policy = ",".join(map(str, mask))
    trace = [
        "taskset", "-c", policy, "strace", "-qq", "-ff",
        "-o", str(files / "trace"),
        "-e", "trace=prctl,sched_setaffinity,sched_getaffinity",
    ]
    if deny:
        trace.extend(["-e", "inject=sched_setaffinity:error=EPERM"])
    reader = base / ("read-" + arm)
    answer = BytesIO(subprocess.check_output([*trace, reader, case, str(workers)], timeout=30))
    status, output = field(answer), field(answer)
    assert not answer.read()
    logs = [p.read_text() for p in files.glob("trace.*")]
    scan, = [log for log in logs if 'PR_SET_NAME, "mibz2-scan"' in log]
    assert sum(log.count("sched_setaffinity(") for log in logs) == 1
    selected = mask[-1 if arm == "end" or len(mask) == 1 else -2]
    req = rf"sched_setaffinity\(0, 128, \[{selected}\]\)\s+= "
    if deny:
        assert re.search(req + "-1 EPERM .*INJECTED", scan), scan
        assert status.startswith(b"Err(") and b"scanner placement" in status, status
        assert not output
    else:
        assert re.search(req + "0", scan), scan
        got = rf"sched_getaffinity\(0, 128, \[{selected}\]\)\s+= [1-9]"
        assert re.search(got, scan.split("sched_setaffinity(")[1]), scan
        assert status == f"Ok({len(plain)})".encode() and output == plain
    print(arm, workers, policy, "CPU", selected, "denied, zero delivered" if deny else "verified")


if __name__ == "__main__":
    assert __debug__
    cpus = sorted(os.sched_getaffinity(0))
    assert len(cpus) >= 4
    root = Path(sys.argv[1]).resolve()
    for kind in ("end", "inner"):
        for width in (6, 7):
            for group in ([cpus[-1]], [cpus[0], cpus[2], cpus[3]], cpus):
                with tempfile.TemporaryDirectory() as tmp:
                    run(Path(tmp), root, kind, width, group, False)
            with tempfile.TemporaryDirectory() as tmp:
                run(Path(tmp), root, kind, width, cpus, True)
