"""Run one pinned v4 invocation and record child-specific resources (wait4).

Usage: python3 -I data/run_v4.py OUT_PREFIX BINARY ARGS...
Writes OUT_PREFIX.txt (stdout+stderr) and OUT_PREFIX.process.json; refuses to overwrite.
"""
import hashlib
import json
import os
import subprocess
import sys
import time
from pathlib import Path

prefix, binary, *args = sys.argv[1:]
out = Path(prefix + ".txt")
meta = Path(prefix + ".process.json")
if out.exists() or meta.exists():
    sys.exit(f"refusing to overwrite {out}")
digest = hashlib.sha256(Path(binary).read_bytes()).hexdigest()
load0 = Path("/proc/loadavg").read_text().strip()
t0 = time.monotonic()
with out.open("wb") as fh:
    proc = subprocess.Popen(
        ["taskset", "-c", "0", binary, *args], stdout=fh, stderr=subprocess.STDOUT
    )
    _, status, ru = os.wait4(proc.pid, 0)
wall = time.monotonic() - t0
rc = os.waitstatus_to_exitcode(status)
meta.write_text(
    json.dumps(
        {
            "argv": ["taskset", "-c", "0", binary, *args],
            "binary_sha256": digest,
            "returncode": rc,
            "wall_s": round(wall, 3),
            "user_s": ru.ru_utime,
            "system_s": ru.ru_stime,
            "maxrss_kib": ru.ru_maxrss,
            "minflt": ru.ru_minflt,
            "majflt": ru.ru_majflt,
            "nvcsw": ru.ru_nvcsw,
            "nivcsw": ru.ru_nivcsw,
            "loadavg_before": load0,
            "loadavg_after": Path("/proc/loadavg").read_text().strip(),
        },
        indent=1,
    )
    + "\n"
)
print(prefix, "rc", rc, "wall", round(wall, 2))
sys.exit(rc)
