"""Run one frozen v10 development or held-out invocation and retain its process resource receipt."""

import datetime
import json
import os
import subprocess
import sys
import time
from pathlib import Path

binary, corpus, phase, output = sys.argv[1:]
assert phase in {"train", "bench"}
if Path(output).exists():
    raise SystemExit("refusing to overwrite an existing invocation")
command = [
    "taskset",
    "-c",
    "2",
    binary,
    "v10-" + phase,
    corpus,
    "--repeats",
    "3" if phase == "train" else "7",
]
started = datetime.datetime.now(datetime.timezone.utc).isoformat()
load_before = os.getloadavg()
wall = time.monotonic()
with Path(output).open("w") as out, Path(output + ".stderr").open("w") as err:
    with subprocess.Popen(command, stdout=out, stderr=err) as result:
        _, status, r = os.wait4(result.pid, 0)
        result.returncode = os.waitstatus_to_exitcode(status)
wall_s = time.monotonic() - wall
load_after = os.getloadavg()
receipt = {
    "command": command,
    "started_utc": started,
    "returncode": result.returncode,
    "wall_s": wall_s,
    "user_s": r.ru_utime,
    "system_s": r.ru_stime,
    "maxrss_kib": r.ru_maxrss,
    "minor_faults": r.ru_minflt,
    "major_faults": r.ru_majflt,
    "voluntary_context_switches": r.ru_nvcsw,
    "involuntary_context_switches": r.ru_nivcsw,
    "loadavg_before": list(load_before),
    "loadavg_after": list(load_after),
}
Path(output + ".process.json").write_text(json.dumps(receipt, indent=2) + "\n")
raise SystemExit(result.returncode)
