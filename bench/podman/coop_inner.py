"""Inside the housing container: one cooperative preparation, measurement or fact-finding call.

Run by bench/podman/housing.py (Housed) for the host's trusted cooperative driver, from the
read-only runner snapshot at /runner, in the exact-pin source at /work (the working directory).
It uses the snapshot's bench/cooperative.py for the shared measurement loop, and the pin's own
bench/coop_measure.py as the measurement procedure, exactly as a native run of that pin would.
It writes one JSON result to the output mount and nothing else; batch state, markers, bundles
and receipts are the host's.

    python3 -I coop_inner.py facts|prepare|measure PLAN DIGEST OUT [INDEX REMAINING]
"""

import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

RUNNER = Path(__file__).resolve().parents[2]


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


def digest(data):
    return hashlib.sha256(data).hexdigest()


def main(argv):
    verb, plan_path, expected, out = argv[:4]
    plan = json.loads(Path(plan_path).read_text())
    coop = load("cooperative", RUNNER / "bench" / "cooperative.py")
    if coop.registration_digest(plan) != expected:
        raise SystemExit("coop_inner: the plan in the container is not the registered plan")
    # the pin's measurement procedure (a fixture may name another)
    os.environ.setdefault("COOP_MEASURE_MODULE", str(Path.cwd() / "bench" / "coop_measure.py"))
    os.environ.setdefault(
        "COOP_KERNEL_BENCH_MODULE", str(Path.cwd() / "bench" / "coop_kernel_bench.py")
    )
    if verb == "facts":
        tools = []
        for cmd in (["rustc", "-vV"], ["cargo", "-V"]):
            try:
                tools.append(subprocess.run(cmd, capture_output=True, text=True, timeout=60).stdout)
            except (OSError, subprocess.SubprocessError) as exc:
                tools.append(f"{cmd[0]}: {exc}\n")
        result = {"affinity": sorted(os.sched_getaffinity(0)), "toolchain": "".join(tools)}
        if "commands" in plan:
            result["executables"] = {
                arm: digest(Path(shutil.which(command[0]) or command[0]).read_bytes())
                for arm, command in plan["commands"].items()
            }
    elif verb == "prepare":
        if "measure" in plan:
            prepare = getattr(coop.measure_module(), "prepare_batch", None)
        elif "kernel_bench" in plan:
            prepare = getattr(coop.kernel_bench_module(), "prepare_batch", None)
        else:
            prepare = None
        if prepare is not None:
            prepare(plan)
        result = {"prepared": prepare is not None}
    elif verb == "measure":
        index, remaining = int(argv[4]), float(argv[5])
        spent = plan["budget_seconds"] - remaining
        samples, machine = coop.measure(plan, index, spent, time.monotonic())
        result = {"samples": samples, "machine": machine}
    else:
        raise SystemExit(f"coop_inner: unknown verb {verb}")
    tmp = Path(out + ".tmp")
    tmp.write_text(json.dumps(result, sort_keys=True))
    tmp.replace(out)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
