#!/usr/bin/env python3
"""Runner for bench-contended-first-touch-i9 (see PREDICTIONS.md; research only, decides nothing in production).

  ft_run.py probe [--bin BIN]                       what this host can count and record (never fails)
  ft_run.py run --out OUT.jsonl --bin BIN --dump X1.dump --input X4.bz2 [--reps-time 7 --reps-count 3 --smoke]

Phases (each a rotated order so drift reaches every cell alike):
  time     every micro cell (W 1,2,4,6,8,10 x shared/separate x fresh/populated x pace 0/burst) and both in-situ
           cells, no counters, wall and rusage as the probe reports them
  count    cells W 1,4,10 (micro) and both in-situ cells, one `perf stat --delay=-1 --control fifo` process per
           counter group, so only the probe's bracket is counted and nothing is multiplexed
  imc      the same micro cells under `perf stat -a` on the memory controller (uncore_imc data_reads/data_writes)
  profile  `perf record -e cycles:k -c N` of the fresh cells, kernel symbols only; skipped, and the report says so, where the
           kernel's addresses are hidden from this user (kptr_restrict 1 on the i9: the first attempt's preflight found it)
A job that fails is recorded as {"failed": ...} and the run goes on; the scorer then reads the cell as missing.
The in-situ `-drop` cell counts only the free of the call's result (the call's own bracket closes before it).
Workers are pinned one per physical core (the first logical CPU of each core); the idle main thread sits on a
sibling. THP is never changed: the machine's settings are recorded and AnonHugePages is asserted zero by the scorer.
"""
import argparse, json, os, random, re, shutil, subprocess, sys, tempfile, time

W_SWEEP = [1, 2, 4, 6, 8, 10]
W_COUNT = [1, 4, 10]
PACE_BURST_NS = 4500.0  # per 4 KiB of a segment: PREDICTIONS.md section 3
SAMPLE_CYCLES = 250000  # about 20,000 samples a second of kernel time per core at 4.9 GHz, under the i9's perf_event_max_sample_rate of 25,000


def raw(name, ev, um, cm=0):
    c = f",cmask={cm}" if cm else ""
    return f"cpu/event={ev:#04x},umask={um:#04x}{c},name={name}/"


GROUPS = {
    "priv": ["cycles", "cycles:u", "cycles:k", "minor-faults", "task-clock"],
    # as research/composition-probes/direct-prefault-128k-i9/counters_rfo.py (#3884) and pmu-i9
    "rfo": ["cycles", "instructions", raw("l2rq_miss", 0x24, 0x3F), raw("l2rq_rfo_miss", 0x24, 0x22), raw("l2rq_all_rfo", 0x24, 0xE2)],
    "llc": ["cycles", "instructions", raw("llc_ref", 0x2E, 0x4F), raw("llc_miss", 0x2E, 0x41), raw("offcore_rfo", 0xB0, 0x04)],
    "tlb": ["cycles", "instructions", raw("st_walk", 0x49, 0x01), raw("st_walk_active", 0x49, 0x10, 1), raw("st_stlb_hit", 0x49, 0x20)],
    "stall": ["cycles", "instructions", raw("stall_mem", 0xA3, 0x14, 20), raw("stall_l1d", 0xA3, 0x0C, 12), raw("rs_sb", 0xA2, 0x08)],
}
IMC = ["uncore_imc/data_reads/", "uncore_imc/data_writes/"]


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


def cores():
    """(worker cpus, main cpu): the first logical CPU of each physical core, a sibling of the first for main"""
    base = "/sys/devices/system/cpu"
    lead, sib = [], {}
    for d in sorted(os.listdir(base), key=lambda s: (len(s), s)):
        if not re.fullmatch(r"cpu\d+", d):
            continue
        try:
            t = open(f"{base}/{d}/topology/thread_siblings_list").read().strip()
        except OSError:
            continue
        ids = []
        for part in t.split(","):
            a, _, b = part.partition("-")
            ids += list(range(int(a), int(b or a) + 1))
        if int(d[3:]) == ids[0] and ids[0] not in lead:
            lead.append(ids[0])
            sib[ids[0]] = ids[1:]
    allowed = sorted(os.sched_getaffinity(0))
    lead = [c for c in lead if c in allowed] or allowed
    main = (sib.get(lead[0]) or [lead[-1]])[0]
    return lead, main


def sh(argv, **kw):
    return subprocess.run(argv, capture_output=True, text=True, **kw)


def probe_host(binp=None):
    out = {"groups": {}, "imc": False, "symbols": False, "note": []}
    out["cpus"], out["main"] = cores()
    out["thp"] = open("/sys/kernel/mm/transparent_hugepage/enabled").read().strip() if os.path.exists("/sys/kernel/mm/transparent_hugepage/enabled") else ""
    if shutil.which("perf") is None:
        out["note"].append("perf not installed")
        return out
    for g, evs in GROUPS.items():
        p = sh(["perf", "stat", "-x,", "-e", ",".join(evs), "--", "true"])
        vals, _ = parse(p.stderr)
        miss = [label(e) for e in evs if vals.get(label(e), vals.get(e)) is None]
        out["groups"][g] = p.returncode == 0 and not miss
        if not out["groups"][g]:
            out["note"].append(f"{g}: {p.stderr.strip()[:100] or miss}")
    p = sh(["perf", "stat", "-a", "-x,", "-e", ",".join(IMC), "--", "sleep", "0.1"])
    vals, _ = parse(p.stderr)
    out["imc"] = p.returncode == 0 and all(vals.get(e) is not None for e in IMC)
    if not out["imc"]:
        out["note"].append("imc: " + p.stderr.strip()[:120])
    with tempfile.TemporaryDirectory(prefix="ftsym-") as d:
        pd = os.path.join(d, "p.data")
        r = sh(["perf", "record", "-q", "-e", "cycles:k", "-c", str(SAMPLE_CYCLES), "-o", pd, "--", "python3", "-c", "x = bytearray(300_000_000); x[::4096] = b'a' * len(x[::4096])"])
        if r.returncode == 0 and os.path.exists(pd):
            rep = sh(["perf", "report", "-i", pd, "--stdio", "--no-children", "--sort", "symbol"])
            out["symbols"] = bool(re.search(r"\[k\] (clear_page|do_anonymous_page|handle_mm_fault|asm_exc_page_fault)", rep.stdout))
        if not out["symbols"]:
            out["note"].append("kernel symbols unresolved or perf record failed: " + (r.stderr.strip()[:100]))
    return out


def cell_args(c):
    if c["kind"] == "insitu":
        return ["insitu", str(c["threads"])]
    return ["micro", str(c["w"]), c["map"], c["pages"], str(c["pace"])]


def cell_id(c):
    if c["kind"] == "insitu":
        return f"insitu-{c['threads']}" + ("-drop" if c.get("drop") else "")
    return f"micro-w{c['w']}-{c['map']}-{c['pages']}-p{int(c['pace'])}"


def micro_cells(ws):
    return [dict(kind="micro", w=w, map=m, pages=p, pace=pace) for w in ws for m in ("shared", "separate") for p in ("fresh", "populated") for pace in (0.0, PACE_BURST_NS)]


def insitu_cells():
    return [dict(kind="insitu", threads=10, cores=0), dict(kind="insitu", threads=8, cores=8)]


def drop_cells():
    """the free of the call's result, counted apart: the call's own bracket closes before it"""
    return [dict(kind="insitu", threads=10, cores=0, drop=True)]


def run_one(binp, dump, inp, cell, env_extra, wrap, tmp, group=None, imc=False, record=False):
    lead, main = env_extra["cpus"], env_extra["main"]
    env = {**os.environ, "FT_CPUS": ",".join(map(str, lead[: max(cell.get("w", 1), 1)])), "FT_MAIN_CPU": str(main)}
    args = cell_args(cell) + ([dump] if cell["kind"] == "micro" else [inp] + (["drop"] if cell.get("drop") else []))
    cmd = [binp, *args]
    pre = []
    if cell["kind"] == "insitu" and cell["cores"]:
        pre = ["taskset", "-c", ",".join(map(str, lead[: cell["cores"]]))]
    csv = pd = None
    if group or imc or record:
        ctl, ack = (os.path.join(tmp, n) for n in ("ctl", "ack"))
        for f in (ctl, ack):
            if os.path.exists(f):
                os.unlink(f)
            os.mkfifo(f)
        env.update(FT_PERF_CTL=ctl, FT_PERF_ACK=ack)
        if record:
            pd = os.path.join(tmp, "perf.data")
            cmd = ["perf", "record", "-q", "-e", "cycles:k", "-c", str(SAMPLE_CYCLES), "--delay=-1", "--control", f"fifo:{ctl},{ack}", "-o", pd, "--", *pre, *cmd]
        else:
            csv = os.path.join(tmp, "csv")
            evs = IMC if imc else GROUPS[group]
            cmd = ["perf", "stat", "--delay=-1", "--control", f"fifo:{ctl},{ack}", *(["-a"] if imc else []), "-x,", "-e", ",".join(evs), "-o", csv, "--", *pre, *cmd]
    else:
        cmd = [*pre, *cmd]
    load = os.getloadavg()[0]
    try:
        p = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=1800)
    except subprocess.TimeoutExpired:
        return {"failed": "timeout", "cmd": " ".join(cmd), "load1": load}
    if p.returncode != 0:
        return {"failed": f"rc={p.returncode}", "cmd": " ".join(cmd), "stderr": p.stderr[-600:], "load1": load}
    try:
        res = json.loads(p.stdout.strip().splitlines()[-1])
    except (ValueError, IndexError):
        return {"failed": "no result line", "cmd": " ".join(cmd), "stderr": p.stderr[-600:], "load1": load}
    rec = {"result": res, "load1": load}
    if csv:
        vals, en = parse(open(csv).read())
        evs = IMC if imc else GROUPS[group]
        rec["counts"] = {label(e): vals.get(label(e), vals.get(e)) for e in evs}
        rec["enabled"] = {label(e): en.get(label(e), en.get(e)) for e in evs}
        if imc:  # perf scales these to MiB when the unit is known; keep the unit line
            rec["imc_units"] = [l for l in open(csv).read().splitlines() if "uncore_imc" in l][:2]
    if record:
        rep = sh(["perf", "report", "-i", pd, "--stdio", "--no-children", "--sort", "symbol", "--percent-limit", "0.2"])
        rec["profile"] = rep.stdout
        os.unlink(pd)
    return rec


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("probe")
    r = sub.add_parser("run")
    r.add_argument("--out", required=True)
    r.add_argument("--bin", required=True)
    r.add_argument("--dump", required=True)
    r.add_argument("--input", required=True)
    r.add_argument("--reps-time", type=int, default=7)
    r.add_argument("--reps-count", type=int, default=3)
    r.add_argument("--reps-profile", type=int, default=2)
    r.add_argument("--smoke", action="store_true", help="W 1 and 4 only, one repeat of each phase (plumbing)")
    a = ap.parse_args()
    host = probe_host()
    if a.cmd == "probe":
        print(json.dumps(host))
        return
    ws, wc = (W_SWEEP, W_COUNT)
    if a.smoke:
        ws, wc, a.reps_time, a.reps_count, a.reps_profile = [1, 4], [1, 4], 1, 1, 1
    micro_t = micro_cells(ws)
    cells_t = micro_t + insitu_cells()
    cells_c = micro_cells(wc) + insitu_cells() + drop_cells()
    cells_p = [c for c in micro_cells(wc) if c["pages"] == "fresh"] + insitu_cells() + drop_cells()
    jobs = []
    for rep in range(a.reps_time):
        order = cells_t[rep % len(cells_t):] + cells_t[: rep % len(cells_t)]
        jobs += [("time", rep, c, None) for c in order]
    groups = [g for g in GROUPS if host["groups"].get(g)]
    for rep in range(a.reps_count):
        k = rep % len(cells_c)
        for c in cells_c[k:] + cells_c[:k]:
            jobs += [("count", rep, c, g) for g in groups]
            if host["imc"]:
                jobs.append(("imc", rep, c, "imc"))
    if host["symbols"]:
        for rep in range(a.reps_profile):
            k = rep % len(cells_p)
            jobs += [("profile", rep, c, "record") for c in cells_p[k:] + cells_p[:k]]
    print(f"{len(jobs)} runs; host: {json.dumps({k: host[k] for k in ('groups', 'imc', 'symbols')})} {host['note']}", file=sys.stderr)
    t0 = time.time()
    with tempfile.TemporaryDirectory(prefix="ft-") as tmp, open(a.out, "w") as out:
        out.write(json.dumps({"meta": True, "host": host, "burst_ns": PACE_BURST_NS, "sample_cycles": SAMPLE_CYCLES, "w_sweep": ws, "w_count": wc}) + "\n")
        for i, (phase, rep, c, g) in enumerate(jobs):
            rec = run_one(a.bin, a.dump, a.input, c, host, None, tmp, group=g if phase == "count" else None, imc=phase == "imc", record=phase == "profile")
            rec.update(phase=phase, rep=rep, cell=cell_id(c), cellspec=c, group=g)
            if "failed" in rec:
                print(f"  FAILED {rec['cell']} {phase}: {rec['failed']} {rec.get('stderr', '')[-200:]}", file=sys.stderr)
            out.write(json.dumps(rec) + "\n")
            out.flush()
            if i % 40 == 0:
                print(f"  {i}/{len(jobs)} {time.time() - t0:.0f}s", file=sys.stderr)


main()
