#!/usr/bin/env python3
"""Off-i9 mapping check. Difference a second sweep to subtract common setup and warmup."""
import json
import os
import subprocess

from prepare import BIN, TREE, WORK, measure
from counters import Binary
from study import kernel
import attribute


def simulate(name, repeats):
    binary = Binary(BIN / "kernel", TREE)
    path = WORK / f"{name}-{repeats}.cg"
    command, validate = kernel(name, 1, dry=True)
    command[-1] = repeats
    tool = os.environ.get("VALGRIND", "valgrind")
    result = subprocess.run([tool, "--tool=callgrind", "--dump-instr=yes", "--dump-line=no",
        "--cache-sim=yes", "--I1=32768,8,64", "--D1=32768,8,64", "--LL=262144,4,64",
        f"--callgrind-out-file={path}", *map(str, command)], capture_output=True, text=True)
    (WORK / f"{name}-{repeats}.log").write_text(result.stderr)
    result.check_returncode()
    row = json.loads(result.stdout)
    for field in ("blocks", "m", "letters", "records", "rows"):
        row[field] /= repeats
    _, work = validate(json.dumps(row))
    events, own, _ = attribute.callgrind(path, binary)
    totals = {}
    for addr, values in own.items():
        stage = binary.stage_of[addr][0]
        costs = totals.setdefault(stage, dict.fromkeys(("Ir", "Dr", "Dw", "D1mr", "D1mw", "DLmr", "DLmw"), 0))
        for k in costs:
            costs[k] += values[events.index(k)]
    return totals, work


def main():
    result = dict(kind="simulation_only", binary_sha256=measure.sha256(BIN / "kernel"),
                  tool=measure.sh(os.environ.get("VALGRIND", "valgrind"), "--version").strip())
    for name, target, control in [("open", "chase_or_walk", "lazy_induction"),
                                  ("lazy", "lazy_induction", "chase_or_walk")]:
        first, work = simulate(name, 1)
        second, _ = simulate(name, 2)
        delta = {k: v - first[target][k] for k, v in second[target].items()}
        if delta["Ir"] <= 0 or second[control]["Ir"] != first[control]["Ir"]:
            raise ValueError(f"{name}: missing or mixed phases")
        result[name] = dict(target=target, simulated_delta=delta, control=control, control_delta_Ir=0, work=work)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
