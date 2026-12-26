#!/usr/bin/env python3
"""Runner for ten-worker-memory-traffic i9 comparison (base 0.5.38 vs A2 = a2.patch).

Phases:
  probe   check available perf groups and uncore IMC counters (never fails)
  run     verify exact digests, then rotated paired rounds for:
            - time: 12 paired x4 10T, 6 base x4 8T (diagnostic), 6 paired text 10T (if given)
            - imc:  6 paired x4 10T + 3 base x4 8T under `perf stat -a --delay=-1 --control fifo`
            - count: 3 paired x4 10T per unmultiplexed core group (priv, rfo, llc, stall)
"""
import argparse, json, os, shutil, subprocess, sys, tempfile, time


def raw(name, ev, um, cm=0):
    c = f",cmask={cm}" if cm else ""
    return f"cpu/event={ev:#04x},umask={um:#04x}{c},name={name}/"


GROUPS = {
    "priv": ["cycles", "cycles:u", "cycles:k", "minor-faults", "task-clock"],
    "rfo": ["cycles", "instructions", raw("l2rq_miss", 0x24, 0x3F), raw("l2rq_rfo_miss", 0x24, 0x22), raw("l2rq_all_rfo", 0x24, 0xE2)],
    "llc": ["cycles", "instructions", raw("llc_ref", 0x2E, 0x4F), raw("llc_miss", 0x2E, 0x41), raw("offcore_rfo", 0xB0, 0x04)],
    "stall": ["cycles", "instructions", raw("stall_mem", 0xA3, 0x14, 20), raw("stall_l1d", 0xA3, 0x0C, 12), raw("rs_sb", 0xA2, 0x08)],
}
IMC = ["uncore_imc/data_reads/", "uncore_imc/data_writes/"]


def probe():
    out = {"perf": shutil.which("perf"), "groups": {}, "imc": False}
    if not out["perf"]:
        return out
    for g, evs in GROUPS.items():
        r = subprocess.run(
            ["perf", "stat", "-x,", "-e", ",".join(evs), "--", "true"],
            capture_output=True, text=True,
        )
        out["groups"][g] = r.returncode == 0 and "<not supported>" not in r.stderr
    r = subprocess.run(
        ["perf", "stat", "-a", "-x,", "-e", ",".join(IMC), "--", "true"],
        capture_output=True, text=True,
    )
    out["imc"] = r.returncode == 0 and "<not supported>" not in r.stderr and "<not counted>" not in r.stderr
    return out


def run_once(exe, path, threads, verify=False, events=None, system_wide=False):
    cmd = [exe, path, str(threads), "--keep"]
    if verify:
        cmd.append("--verify")
    if events is None:
        r = subprocess.run(cmd, capture_output=True, text=True)
        if r.returncode != 0:
            return {"failed": r.stderr.strip() or f"exit {r.returncode}"}
        return json.loads(r.stdout.strip())
    with tempfile.TemporaryDirectory() as td:
        ctl = os.path.join(td, "ctl")
        ack = os.path.join(td, "ack")
        os.mkfifo(ctl)
        os.mkfifo(ack)
        env = dict(os.environ, TM_PERF_CTL=ctl, TM_PERF_ACK=ack)
        pcmd = ["perf", "stat", "-x,"]
        if system_wide:
            pcmd.append("-a")
        pcmd += ["--delay=-1", "--control", f"fifo:{ctl},{ack}", "-e", ",".join(events), "--"] + cmd
        r = subprocess.run(pcmd, capture_output=True, text=True, env=env)
        if r.returncode != 0:
            return {"failed": r.stderr.strip() or f"perf exit {r.returncode}"}
        rec = json.loads(r.stdout.strip())
        rec["perf_lines"] = [ln for ln in r.stderr.splitlines() if ln.strip()]
        return rec


def emit(fh, obj):
    fh.write(json.dumps(obj) + "\n")
    fh.flush()


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("probe")
    rp = sub.add_parser("run")
    rp.add_argument("--out", required=True)
    rp.add_argument("--base", required=True)
    rp.add_argument("--cand", required=True)
    rp.add_argument("--x4", required=True)
    rp.add_argument("--x1", required=True)
    rp.add_argument("--text", default="")
    rp.add_argument("--reps-time", type=int, default=12)
    rp.add_argument("--reps-imc", type=int, default=6)
    rp.add_argument("--reps-count", type=int, default=3)
    args = ap.parse_args()

    if args.cmd == "probe":
        print(json.dumps(probe(), indent=2))
        return

    bins = {"base": args.base, "A2": args.cand}
    with open(args.out, "w") as fh:
        # 1. Exact digest verification (outside timing/counter phases)
        for arm in ("base", "A2"):
            for corp, path in [("x1", args.x1), ("x4", args.x4)]:
                rec = run_once(bins[arm], path, 10, verify=True)
                rec.update(phase="verify", arm=arm, corpus=corp, threads=10, round=0)
                emit(fh, rec)

        # 2. Time phase (uninstrumented call_ms + rusage)
        for r in range(args.reps_time):
            order = ("base", "A2") if r % 2 == 0 else ("A2", "base")
            for arm in order:
                rec = run_once(bins[arm], args.x4, 10)
                rec.update(phase="time", arm=arm, corpus="x4", threads=10, round=r)
                emit(fh, rec)
        for r in range(max(args.reps_time // 2, 1)):
            rec = run_once(bins["base"], args.x4, 8)
            rec.update(phase="time", arm="base", corpus="x4", threads=8, round=r)
            emit(fh, rec)
        if args.text and os.path.isfile(args.text):
            for r in range(max(args.reps_time // 2, 1)):
                order = ("base", "A2") if r % 2 == 0 else ("A2", "base")
                for arm in order:
                    rec = run_once(bins[arm], args.text, 10)
                    rec.update(phase="time", arm=arm, corpus="text", threads=10, round=r)
                    emit(fh, rec)

        # 3. IMC phase (wall time + DRAM reads/writes in the exact same FIFO bracket)
        for r in range(args.reps_imc):
            order = ("base", "A2") if r % 2 == 0 else ("A2", "base")
            for arm in order:
                rec = run_once(bins[arm], args.x4, 10, events=IMC, system_wide=True)
                rec.update(phase="imc", arm=arm, corpus="x4", threads=10, round=r)
                emit(fh, rec)
        for r in range(max(args.reps_imc // 2, 1)):
            rec = run_once(bins["base"], args.x4, 8, events=IMC, system_wide=True)
            rec.update(phase="imc", arm="base", corpus="x4", threads=8, round=r)
            emit(fh, rec)

        # 4. Core PMU phase (<=3 programmable events per group, no multiplexing)
        for gname, evs in GROUPS.items():
            for r in range(args.reps_count):
                order = ("base", "A2") if r % 2 == 0 else ("A2", "base")
                for arm in order:
                    rec = run_once(bins[arm], args.x4, 10, events=evs, system_wide=False)
                    rec.update(phase="count", group=gname, arm=arm, corpus="x4", threads=10, round=r)
                    emit(fh, rec)


if __name__ == "__main__":
    main()
