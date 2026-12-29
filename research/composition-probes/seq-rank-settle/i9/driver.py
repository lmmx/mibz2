#!/usr/bin/env python3
"""Delegate the unmodified run to ab, recording the compiled kernels in the batch identity."""

import json
import os
import subprocess
import sys

sys.dont_write_bytecode = True

from prepare import PLAN, ROOT, cache_dir, prepared  # noqa: E402

work = cache_dir()
args = sys.argv[1:]
ab = work / "base-default/release/examples/ab"
os.environ["SEQ_BUILD"] = str(work)
if args == ["env", "--facts"]:
    from readback import verify_code

    plan = json.loads(PLAN.read_text())
    extra = prepared(work, plan, True)
    verify_code(extra)
    host = json.loads(subprocess.check_output([ab, *args], cwd=ROOT))
    print(json.dumps({**host, "sequential_reader": extra}))
elif args and args[0] in ("run", "settle", "telemetry-check"):
    os.execv(ab, [str(ab), *args])
else:
    sys.exit("expected env --facts, run, settle or telemetry-check")
