"""Time one `swarm.py depart` on a clone, by git subcommand. The tool itself is not changed.

    python3 profile.py path/to/swarm.py path/to/clone

`depart` may fetch into the clone, so give it a copy.
"""

import collections
import importlib.util
import pathlib
import resource
import subprocess
import sys
import time

spec = importlib.util.spec_from_file_location("swarm", sys.argv[1])
swarm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(swarm)
swarm.REPO = pathlib.Path(sys.argv[2]).resolve()
seconds, calls, run = collections.Counter(), collections.Counter(), subprocess.run


def timed(argv, **kw):
    start = time.monotonic()
    result = run(argv, **kw)
    name = " ".join(argv[3:5])
    seconds[name] += time.monotonic() - start
    calls[name] += 1
    return result


subprocess.run = timed
start = time.monotonic()
status = swarm.depart()
wall = time.monotonic() - start
used = resource.getrusage(resource.RUSAGE_CHILDREN)
print(f"exit {status}, {wall:.2f} s, git CPU {used.ru_utime + used.ru_stime:.2f} s")
for name, spent in seconds.most_common():
    print(f"  {spent:8.2f} s {calls[name]:6d} x git {name}")
