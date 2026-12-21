#!/usr/bin/env python3
"""Archive the compiled clocks in ab env's machine facts. Delegate all timing to stock ab."""
import json
import os
import subprocess
import sys

sys.dont_write_bytecode = True
import build  # noqa: E402


if __name__ == "__main__":
    args = sys.argv[1:]
    if args == ["env", "--facts"]:
        receipt = build.prepare()
        facts = json.loads(subprocess.check_output([build.AB, *args], text=True))
        facts["post_mtf_build"] = receipt
        print(json.dumps(facts))
    else:
        build.prepared()
        os.execv(build.AB, [str(build.AB), *args])
