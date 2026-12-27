#!/usr/bin/env python3
"""Runner for bench-frame-pool-i9. The grid is plan.py's and the gate's rule is score.py's; nothing
here chooses a cell or reads a time.

  fp_run.py machine
  fp_run.py run --out runs.jsonl --bins bins.json --files files.json [--smoke]

bins.json: {"default/base": path, ...}; files.json: {"x4": path, ...}. A named cell whose binary or
file is missing stops the run before anything is measured. The order is: every arm's output and
route, the gate, and only if the gate opens, the time phase. --smoke is the protocol test's: the
same order with one round of each cell, no pause, and the gate's answer taken from FP_SMOKE_GATE.
Its records cannot pass the scorer.
"""

import argparse
import json
import os
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plan
import score

IMC = ("uncore_imc/data_reads/", "uncore_imc/data_writes/")


def text(p):
    try:
        with open(p) as f:
            return f.read()
    except OSError:
        return ""


def machine():
    huge = [x.split()[1] for x in text("/proc/meminfo").splitlines() if x.startswith("AnonHugePages:")]
    model = [
        x.split(":", 1)[1].strip() for x in text("/proc/cpuinfo").splitlines() if x.startswith("model name")
    ]
    r = subprocess.run(
        ["perf", "stat", "-a", "-x,", "-e", ",".join(IMC), "--", "sleep", "0.1"],
        capture_output=True,
        text=True,
    )
    return {
        "cpu": model[0] if model else None,
        "cpus": len(os.sched_getaffinity(0)),
        "thp": text("/sys/kernel/mm/transparent_hugepage/enabled").strip(),
        "anon_huge_kb": int(huge[0]) if huge else None,
        "kernel": os.uname().release,
        # read as the scorer will read it: both counters, a known unit, something counted
        "imc": r.returncode == 0
        and not isinstance(score.imc_bytes({"perf_lines": r.stderr.splitlines()}), str),
    }


def busy_ticks():
    v = [int(x) for x in text("/proc/stat").splitlines()[0].split()[1:9]]
    return sum(v) - v[3] - v[4]


def settle(seconds):
    """The pause before a counted run, and how many CPUs other work kept busy in it (recorded only)."""
    a = busy_ticks()
    time.sleep(seconds)
    return round((busy_ticks() - a) / os.sysconf("SC_CLK_TCK") / seconds, 3) if seconds else None


def decode(cmd, env=None):
    r = subprocess.run(cmd, capture_output=True, text=True, env=env)
    if r.returncode != 0:
        return {"failed": (r.stderr.strip() or "no message")[-400:], "exit": r.returncode}, r.stderr
    return json.loads(r.stdout.strip()), r.stderr


def counted(cmd):
    """The memory controller, machine-wide, from the probe's `enable` to its `disable`."""
    with tempfile.TemporaryDirectory() as td:
        ctl, ack = os.path.join(td, "ctl"), os.path.join(td, "ack")
        os.mkfifo(ctl)
        os.mkfifo(ack)
        perf = ["perf", "stat", "-a", "-x,", "--delay=-1", "--control", f"fifo:{ctl},{ack}"]
        rec, err = decode(
            [*perf, "-e", ",".join(IMC), "--", *cmd], dict(os.environ, TM_PERF_CTL=ctl, TM_PERF_ACK=ack)
        )
    rec["perf_lines"] = [x for x in err.splitlines() if x.strip()]
    return rec


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("machine")
    rp = sub.add_parser("run")
    for a in ("--out", "--bins", "--files"):
        rp.add_argument(a, required=True)
    rp.add_argument("--smoke", action="store_true")
    args = ap.parse_args()
    if args.cmd == "machine":
        print(json.dumps(machine(), indent=2))
        return
    with open(args.bins) as f:
        bins = json.load(f)
    with open(args.files) as f:
        files = json.load(f)
    for x, a, c in plan.checks():
        for p in (bins.get(f"{x}/{a}"), files.get(c)):
            if not p or not os.path.isfile(p):
                sys.exit(f"registered cell {x} {a} {c} cannot run: {p!r} is missing")
    smoke, rows = args.smoke, []

    with open(args.out, "x") as fh:

        def emit(phase, layout, arm, file, rnd, *flags, count=False, pause=0.0):
            exe = bins[f"{layout}/{arm}"]
            others = settle(0 if smoke else pause)
            if not smoke:
                subprocess.run([exe, "--prespin", str(plan.PRESPIN_MS)], capture_output=True, check=True)
            cmd = [exe, files[file], str(plan.THREADS), *flags]
            rec = counted(cmd) if count else decode(cmd)[0]
            rec |= dict(phase=phase, layout=layout, arm=arm, file=file, round=rnd, others_busy=others)
            rows.append(rec)
            fh.write(json.dumps(rec) + "\n")
            fh.flush()

        rows.append({"phase": "machine", "smoke": smoke, **machine()})
        fh.write(json.dumps(rows[0]) + "\n")
        for x, a, c in plan.checks():
            emit("check", x, a, c, 0)
            emit("route", x, a, c, 0, "--route")
        for r in range(1 if smoke else plan.GATE_ROUNDS):
            for a in plan.order(plan.ARMS, r):
                emit("gate", "default", a, "x4", r, count=True, pause=plan.GATE_SETTLE_S)
        fh.flush()

        got = score.gate(rows)
        if smoke:
            got["decision"] = os.environ["FP_SMOKE_GATE"]
        print(json.dumps({"gate": got}, indent=2), flush=True)
        if got["decision"] != "OPEN":
            return
        for x in plan.LAYOUTS:
            for a in plan.ARMS:
                for c in plan.FILES:
                    emit("warm", x, a, c, 0)
        for rnd, c, x, a in plan.visits():
            if not smoke or rnd == 0:
                emit("time", x, a, c, rnd)


if __name__ == "__main__":
    main()
