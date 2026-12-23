#!/usr/bin/env python3
"""Counter runner for bench-long-visit-pmu-i9 (see PREDICTIONS.md).

  pmu_run.py probe                       which event groups this host counts (never fails)
  pmu_run.py run --out OUT.jsonl --corpus NAME=DUMP:MAXBLOCKS ... --build NAME=BIN ...
                 [--repeats 3] [--warm-reps 5] [--fresh-reps 3] [--smoke]

One `perf stat --delay=-1 --control fifo` process per (build, corpus, mode, stream, group, repeat):
only the bracket inside lv_pmu is counted (dump load and stream building are not). Every group holds
at most three programmable events beside the fixed counters, so nothing is multiplexed; a record
whose `enabled` is below 100% is refused by the scorer. Repeats are the outer loop and the stream
order rotates per repeat, so slow drift reaches every stream alike. A host with no PMU (a VM) still
produces the region times with `counts: null`, so the recipe validates anywhere.
"""
import argparse, json, os, shutil, subprocess, sys, tempfile, time


def raw(name, ev, um, cm=0):
    c = f",cmask={cm}" if cm else ""
    return f"cpu/event={ev:#04x},umask={um:#04x}{c},name={name}/"


# Skylake / Comet Lake core PMU (Intel SDM encodings, as bench/counters.py and counters_rfo.py).
GROUPS = {
    "br": ["cycles", "instructions", raw("misp_all", 0xC5, 0x00), raw("misp_cond", 0xC5, 0x01), raw("br_all", 0xC4, 0x00)],
    "fe": ["cycles", "instructions", raw("recovery_cyc", 0x0D, 0x01, 1), raw("baclears", 0xE6, 0x01), raw("idq_not_deliv", 0x9C, 0x01)],
    "mem": ["cycles", "instructions", raw("ml_l1_miss", 0xD1, 0x08), raw("ml_l2_miss", 0xD1, 0x10), raw("ml_l3_hit", 0xD1, 0x04)],
    "stall": ["cycles", "instructions", raw("stall_mem", 0xA3, 0x14, 20), raw("stall_l1d", 0xA3, 0x0C, 12), raw("rs_sb", 0xA2, 0x08)],
    "ret": ["cycles", "instructions", raw("uops_ret", 0xC2, 0x02), raw("ld_sf_block", 0x03, 0x02), raw("split_st", 0xD0, 0x42)],
    "priv": ["cycles", "cycles:u", "cycles:k", "minor-faults", "task-clock"],
    # same encodings as research/composition-probes/direct-prefault-128k-i9/counters_rfo.py (#3884)
    "rfo": ["cycles", "instructions", raw("l2rq_miss", 0x24, 0x3F), raw("l2rq_rfo_miss", 0x24, 0x22), raw("l2rq_all_rfo", 0x24, 0xE2)],
}
WARM_GROUPS = ["br", "fe", "mem", "stall", "ret", "priv"]
FRESH_GROUPS = ["priv", "rfo"]
WARM_STREAMS = ["short", "real", "long", "fix64", "sorted64", "hot", "per"]
FRESH_STREAMS = ["short", "real", "long"]
B034_STREAMS = ["short", "real"]
B034_GROUPS = ["br", "mem", "priv"]


def label(ev):
    if "name=" in ev:
        return ev.split("name=", 1)[1].split("/", 1)[0].split(",", 1)[0]
    return ev


def parse(text):
    vals, en = {}, {}
    for line in text.splitlines():
        p = line.strip().split(",")
        if len(p) < 3 or line.startswith("#"):
            continue
        try:
            v = float(p[0])
        except ValueError:
            v = None
        vals[p[2]] = v
        try:
            en[p[2]] = float(p[4]) if len(p) > 4 and p[4] else 100.0
        except ValueError:
            en[p[2]] = 0.0
    return vals, en


def perf_ok():
    if shutil.which("perf") is None:
        return {}, "perf not installed"
    ok, why = {}, []
    for g, evs in GROUPS.items():
        p = subprocess.run(["perf", "stat", "-x,", "-e", ",".join(evs), "--", "true"], capture_output=True, text=True)
        vals, _ = parse(p.stderr)
        miss = [label(e) for e in evs if vals.get(label(e), vals.get(e)) is None]
        ok[g] = p.returncode == 0 and not miss
        if not ok[g]:
            why.append(f"{g}: {p.stderr.strip()[:100] or miss}")
    return ok, "; ".join(why)


def one(binp, dump, maxb, mode, stream, reps, group, ok, tmp, pin):
    env = {**os.environ, "LV_MAX": str(maxb)}
    cmd = [binp, dump, mode, stream, str(reps)]
    counts = en = None
    if ok.get(group):
        ctl, ack, csv = (os.path.join(tmp, n) for n in ("ctl", "ack", "csv"))
        for f in (ctl, ack):
            if os.path.exists(f):
                os.unlink(f)
            os.mkfifo(f)
        env.update(LV_PERF_CTL=ctl, LV_PERF_ACK=ack)
        cmd = [*pin, "perf", "stat", "--delay=-1", "--control", f"fifo:{ctl},{ack}", "-x,", "-e", ",".join(GROUPS[group]), "-o", csv, "--", *cmd]
    else:
        cmd = [*pin, *cmd]
    p = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=1800)
    if p.returncode != 0:
        raise SystemExit(f"{' '.join(cmd)}: rc={p.returncode}\n{p.stderr[-400:]}")
    region = json.loads(p.stdout.strip().splitlines()[-1])
    if ok.get(group):
        vals, enabled = parse(open(csv).read())
        counts = {label(e): vals.get(label(e), vals.get(e)) for e in GROUPS[group]}
        en = {label(e): enabled.get(label(e), enabled.get(e)) for e in GROUPS[group]}
    return {"group": group, "counts": counts, "enabled": en, "region": region}


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("probe")
    r = sub.add_parser("run")
    r.add_argument("--out", required=True)
    r.add_argument("--corpus", action="append", required=True)
    r.add_argument("--build", action="append", required=True)
    r.add_argument("--repeats", type=int, default=3)
    r.add_argument("--warm-reps", type=int, default=5)
    r.add_argument("--fresh-reps", type=int, default=3)
    r.add_argument("--smoke", action="store_true", help="one stream pair and one group per mode")
    a = ap.parse_args()
    ok, why = perf_ok()
    if a.cmd == "probe":
        print(json.dumps({"groups": ok, "note": why}))
        return
    builds = dict(x.split("=", 1) for x in a.build)
    corpora = {}
    for c in a.corpus:
        n, rest = c.split("=", 1)
        d, m = rest.rsplit(":", 1)
        corpora[n] = (d, int(m))
    pin = ["taskset", "-c", str(sorted(os.sched_getaffinity(0))[0])] if shutil.which("taskset") else []
    jobs = []
    for rep in range(a.repeats):
        for cn in corpora:
            for bn in builds:
                for mode, streams, groups, reps in (
                    ("count-warm", WARM_STREAMS, WARM_GROUPS, a.warm_reps),
                    ("count-fresh", FRESH_STREAMS, FRESH_GROUPS, a.fresh_reps),
                ):
                    if bn == "b034":
                        if mode == "count-fresh":
                            continue
                        streams, groups = B034_STREAMS, B034_GROUPS
                    if a.smoke:
                        streams, groups = streams[:2], groups[-1:]
                    k = rep % len(streams)
                    for s in streams[k:] + streams[:k]:
                        for g in groups:
                            jobs.append((rep, bn, cn, mode, s, g, reps))
    print(f"{len(jobs)} counted runs; PMU groups: {ok or 'none'} ({why})", file=sys.stderr)
    t0 = time.time()
    with tempfile.TemporaryDirectory(prefix="lvpmu-") as tmp, open(a.out, "w") as out:
        out.write(json.dumps({"meta": True, "pmu": ok, "why": why, "pin": pin, "builds": builds, "corpora": {k: list(v) for k, v in corpora.items()}}) + "\n")
        for i, (rep, bn, cn, mode, s, g, reps) in enumerate(jobs):
            d, m = corpora[cn]
            rec = one(builds[bn], d, m, mode, s, reps, g, ok, tmp, pin)
            rec.update(rep=rep, build=bn, corpus=cn, mode=mode, stream=s)
            out.write(json.dumps(rec) + "\n")
            out.flush()
            if i % 50 == 0:
                print(f"  {i}/{len(jobs)} {time.time()-t0:.0f}s", file=sys.stderr)


main()
