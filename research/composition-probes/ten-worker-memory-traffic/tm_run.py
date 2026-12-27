#!/usr/bin/env python3
"""Runner for bench-ten-worker-memory-traffic-i9. The grid is plan.py's; nothing here chooses a cell.

  tm_run.py probe
  tm_run.py run --out counts.jsonl --bins bins.json --corpora corpora.json [--smoke]

bins.json: {"default/base": path, ...}; corpora.json: {"x4": path, ...}. A named cell whose binary or
file is missing stops the run before anything is measured. --smoke keeps the grid and cuts the rounds,
the pause and the pre-spin, for the protocol test; its records cannot pass the scorer.
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plan
import score


def raw(name, ev, um, cm=0):
    c = f",cmask={cm}" if cm else ""
    return f"cpu/event={ev:#04x},umask={um:#04x}{c},name={name}/"


GROUPS = {
    "priv": ["cycles", "cycles:u", "cycles:k", "minor-faults", "task-clock"],
    "rfo": [
        "cycles",
        "instructions",
        raw("l2rq_miss", 0x24, 0x3F),
        raw("l2rq_rfo_miss", 0x24, 0x22),
        raw("l2rq_all_rfo", 0x24, 0xE2),
    ],
    "llc": [
        "cycles",
        "instructions",
        raw("llc_ref", 0x2E, 0x4F),
        raw("llc_miss", 0x2E, 0x41),
        raw("offcore_rfo", 0xB0, 0x04),
    ],
    "stall": [
        "cycles",
        "instructions",
        raw("stall_mem", 0xA3, 0x14, 20),
        raw("stall_l1d", 0xA3, 0x0C, 12),
        raw("rs_sb", 0xA2, 0x08),
    ],
}
IMC = ["uncore_imc/data_reads/", "uncore_imc/data_writes/"]


def probe():
    out = {"perf": shutil.which("perf"), "groups": {}, "imc": False}
    if not out["perf"]:
        return out
    bad = ("<not supported>", "<not counted>")
    for g, evs in GROUPS.items():
        r = subprocess.run(
            ["perf", "stat", "-x,", "-e", ",".join(evs), "--", "true"],
            capture_output=True,
            text=True,
        )
        out["groups"][g] = r.returncode == 0 and not any(b in r.stderr for b in bad)
    r = subprocess.run(
        ["perf", "stat", "-a", "-x,", "-e", ",".join(IMC), "--", "sleep", "0.1"],
        capture_output=True,
        text=True,
    )
    # Read as the scorer will read it: both counters, a known unit, something counted.
    got = score.imc_bytes({"perf_lines": r.stderr.splitlines()})
    out["imc"] = r.returncode == 0 and not isinstance(got, str)
    return out


def machine():
    """What the huge-page gate reads, taken before anything is measured."""

    def text(p):
        try:
            with open(p) as f:
                return f.read()
        except OSError:
            return ""

    huge = [
        line.split()[1]
        for line in text("/proc/meminfo").splitlines()
        if line.startswith("AnonHugePages:")
    ]
    return {
        "thp": text("/sys/kernel/mm/transparent_hugepage/enabled").strip(),
        "anon_huge_kb": int(huge[0]) if huge else None,
        "cpus": len(os.sched_getaffinity(0)),
        "kernel": os.uname().release,
    }


def busy_ticks():
    with open("/proc/stat") as f:
        v = [int(x) for x in f.readline().split()[1:9]]
    return sum(v) - v[3] - v[4]


def settle(seconds):
    """The pause before each run, and how many CPUs other work kept busy in it (recorded, never a filter)."""
    a = busy_ticks()
    time.sleep(seconds)
    return round((busy_ticks() - a) / os.sysconf("SC_CLK_TCK") / seconds, 3) if seconds else None


def decode(cmd, env=None):
    r = subprocess.run(cmd, capture_output=True, text=True, env=env)
    if r.returncode != 0:
        return {"failed": (r.stderr.strip() or "no message")[-400:], "exit": r.returncode}, r.stderr
    return json.loads(r.stdout.strip()), r.stderr


def run_once(
    exe,
    path,
    threads,
    *,
    verify=False,
    events=None,
    system_wide=False,
    pause=plan.SETTLE_S,
    spin=plan.PRESPIN_MS,
):
    cmd = [exe, path, str(threads), "--keep"] + (["--verify"] if verify else [])
    others = settle(pause)
    if spin:
        subprocess.run([exe, "--prespin", str(spin)], capture_output=True, check=True)
    if events is None:
        rec, _ = decode(cmd)
    else:
        with tempfile.TemporaryDirectory() as td:
            ctl, ack = os.path.join(td, "ctl"), os.path.join(td, "ack")
            os.mkfifo(ctl)
            os.mkfifo(ack)
            pcmd = ["perf", "stat", "-x,"] + (["-a"] if system_wide else [])
            pcmd += [
                "--delay=-1",
                "--control",
                f"fifo:{ctl},{ack}",
                "-e",
                ",".join(events),
                "--",
            ] + cmd
            rec, err = decode(pcmd, dict(os.environ, TM_PERF_CTL=ctl, TM_PERF_ACK=ack))
            rec["perf_lines"] = [ln for ln in err.splitlines() if ln.strip()]
    rec["others_busy"] = others
    return rec


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("probe")
    rp = sub.add_parser("run")
    rp.add_argument("--out", required=True)
    rp.add_argument("--bins", required=True)
    rp.add_argument("--corpora", required=True)
    rp.add_argument("--smoke", action="store_true")
    args = ap.parse_args()
    if args.cmd == "probe":
        print(json.dumps(probe(), indent=2))
        return
    with open(args.bins) as f:
        bins = json.load(f)
    with open(args.corpora) as f:
        files = json.load(f)
    for b, a, c in plan.verifications():
        for p in (bins.get(f"{b}/{a}"), files.get(c)):
            if not p or not os.path.isfile(p):
                sys.exit(f"registered cell {b} {a} {c} cannot run: {p!r} is missing")
    quick = dict(pause=0, spin=0) if args.smoke else {}
    cut = (lambda n: min(n, 1)) if args.smoke else (lambda n: n)

    with open(args.out, "x") as fh:

        def emit(phase, group, build, arm, corpus, threads, rnd, **kw):
            rec = run_once(bins[f"{build}/{arm}"], files[corpus], threads, **kw, **quick)
            rec.update(
                phase=phase,
                group=group,
                build=build,
                arm=arm,
                corpus=corpus,
                threads=threads,
                round=rnd,
            )
            fh.write(json.dumps(rec) + "\n")
            fh.flush()

        fh.write(json.dumps({"phase": "machine", "smoke": args.smoke, **machine()}) + "\n")
        for b, a, c in plan.verifications():
            emit("verify", None, b, a, c, 10, 0, verify=True)

        def time_round(r, phase):
            for k, (b, c, t, arms, every) in enumerate(plan.TIME):
                if r % every == 0:
                    # successive visits to one cell alternate its order; neighbouring cells differ
                    for a in plan.order(arms, r // every + k):
                        emit(phase, None, b, a, c, t, r)

        for r in range(cut(plan.WARM_ROUNDS)):
            time_round(r, "warm")
        for r in range(cut(plan.TIME_ROUNDS)):
            time_round(r, "time")
        for r in range(cut(plan.IMC_ROUNDS)):
            for a in plan.order(plan.IMC_ARMS, r):
                emit("imc", None, "default", a, "x4", 10, r, events=IMC, system_wide=True)
        for r in range(cut(plan.IMC_8T_ROUNDS)):
            emit("imc", None, "default", "base", "x4", 8, r, events=IMC, system_wide=True)
        for g in plan.COUNT_GROUPS:
            for r in range(cut(plan.COUNT_ROUNDS)):
                for a in plan.order(plan.PAIR, r):
                    emit("count", g, "default", a, "x4", 10, r, events=GROUPS[g])


if __name__ == "__main__":
    main()
