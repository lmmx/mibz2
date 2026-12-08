"""Run one frozen diagnostic invocation and retain its process resource receipt."""
import datetime
import json
import resource
import subprocess
import sys
import time
from pathlib import Path

binary, output = sys.argv[1:]
command = ["taskset", "-c", "0", binary, "directory-bench", "corpora/wikidata.bz2", "--repeats", "7"]
started = datetime.datetime.now(datetime.timezone.utc).isoformat()
wall = time.monotonic()
with Path(output).open("w") as out, Path(output + ".stderr").open("w") as err:
    result = subprocess.run(command, stdout=out, stderr=err, check=False)
r = resource.getrusage(resource.RUSAGE_CHILDREN)
receipt = {
    "command": command,
    "started_utc": started,
    "returncode": result.returncode,
    "wall_s": time.monotonic() - wall,
    "user_s": r.ru_utime,
    "system_s": r.ru_stime,
    "maxrss_kib": r.ru_maxrss,
    "minor_faults": r.ru_minflt,
    "major_faults": r.ru_majflt,
    "voluntary_context_switches": r.ru_nvcsw,
    "involuntary_context_switches": r.ru_nivcsw,
}
Path(output + ".process.json").write_text(json.dumps(receipt, indent=2) + "\n")
raise SystemExit(result.returncode)
