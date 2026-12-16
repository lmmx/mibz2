"""Execute the frozen #3481 controlled follow-up experiments (175 timed children total).
Must be invoked inside an exclusive acquisition of $MIBZ2_HEAVY_LOCK (`flock -x -w 900`).
Records full environment metadata (UTC start/finish, affinity, cgroup quota, loadavg, throttling)
and retains every single observation without retries."""
import argparse
import csv
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import platform
import random
import subprocess as sp
from time import perf_counter_ns

from compile import ARMS, DATA, HERE, OUT, PIN, ROOT
from verify import COUNTS, RESULTS, digest, inputs, parse_ok

CGROUP = Path("/sys/fs/cgroup")
GUARDS = ("text", "random", "records", "runs")
FIELDS = [
    "slot",
    "exp",
    "case",
    "mode",
    "round",
    "arm",
    "utc",
    "process_ns",
    "user_us",
    "system_us",
    "process_minor",
    "process_major",
    "rss_kib",
    "voluntary",
    "involuntary",
    "load1",
    "group_us",
    "throttled_us",
    "nr_throttled",
    *COUNTS,
]


def utc():
    return datetime.now(timezone.utc).isoformat(timespec="milliseconds")


def git_out(*cmd):
    return sp.check_output(cmd, text=True, cwd=ROOT).strip()


def cgroup_counters():
    p = CGROUP / "cpu.stat"
    if not p.exists():
        return [0, 0, 0]
    stats = {s.split()[0]: int(s.split()[1]) for s in p.read_text().splitlines() if len(s.split()) >= 2}
    return [stats.get(k, 0) for k in ("usage_usec", "throttled_usec", "nr_throttled")]


def environment(exp_name, seed):
    cpu_max = (CGROUP / "cpu.max").read_text().strip() if (CGROUP / "cpu.max").exists() else "unknown"
    mem_max = (CGROUP / "memory.max").read_text().strip() if (CGROUP / "memory.max").exists() else "unknown"
    return {
        "exp": exp_name,
        "start_utc": utc(),
        "revision": git_out("git", "rev-parse", "HEAD"),
        "source_pin": PIN,
        "compiler": git_out("rustc", "-vV"),
        "linux": platform.release(),
        "cpu": next(
            (s.split(": ")[-1] for s in Path("/proc/cpuinfo").read_text().splitlines() if s.startswith("model name")),
            "unknown",
        ),
        "nproc": os.cpu_count(),
        "affinity": sorted(os.sched_getaffinity(0)),
        "ticks": os.sysconf("SC_CLK_TCK"),
        "page_bytes": os.sysconf("SC_PAGE_SIZE"),
        "cpu_quota": cpu_max,
        "memory_max": mem_max,
        "loadavg_start": list(os.getloadavg()),
        "seed": seed,
        "arms_sha256": {a: digest(OUT / f"{a}.exe") for a in ARMS},
    }


def run_child(slot, exp_name, case, mode, round_id, arm, expect_bytes, expect_fold, prefault_len=None):
    exe = OUT / f"{arm}.exe"
    path = DATA / f"{case}.bz2"
    cmd = [str(exe), mode, "paid", str(path)]
    env = dict(os.environ)
    if prefault_len is not None:
        env["PREFAULT_LEN"] = str(prefault_len)
    load1 = os.getloadavg()[0]
    start = utc()
    before = cgroup_counters()
    tick = perf_counter_ns()
    with sp.Popen(cmd, stdout=sp.DEVNULL, stderr=sp.PIPE, env=env) as proc:
        line = proc.stderr.read().decode().strip()
        _, status, usage = os.wait4(proc.pid, 0)
        realtime = perf_counter_ns() - tick
        proc.returncode = os.waitstatus_to_exitcode(status)
    after = cgroup_counters()
    group, throttled, nr_thr = [j - i for i, j in zip(before, after)]
    assert proc.returncode == 0, (cmd, proc.returncode, line)
    parsed = parse_ok(line)
    assert parsed["bytes"] == expect_bytes, (cmd, parsed["bytes"], expect_bytes)
    assert parsed["fold"] == expect_fold, (cmd, parsed["fold"], expect_fold)
    return {
        "slot": slot,
        "exp": exp_name,
        "case": case,
        "mode": mode,
        "round": round_id,
        "arm": arm,
        "utc": start,
        "process_ns": realtime,
        "user_us": round(usage.ru_utime * 1e6),
        "system_us": round(usage.ru_stime * 1e6),
        "process_minor": usage.ru_minflt,
        "process_major": usage.ru_majflt,
        "rss_kib": usage.ru_maxrss,
        "voluntary": usage.ru_nvcsw,
        "involuntary": usage.ru_nivcsw,
        "load1": load1,
        "group_us": group,
        "throttled_us": throttled,
        "nr_throttled": nr_thr,
        **parsed,
    }


def load_expected_folds():
    folds = {}
    with (RESULTS / "verification.tsv").open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            folds[r["name"]] = (int(r["bytes"]), int(r["fold"]))
    return folds


def plan_exp1():
    rng = random.Random(34810532)
    items = []
    for r in range(1, 9):
        arms = list(ARMS)
        rng.shuffle(arms)
        for a in arms:
            items.append(("wiki4", "service", r, a))
    assert len(items) == 48
    return items, 34810532


def plan_exp2():
    rng = random.Random(34810533)
    att_arms = ["S", "F", "Q", "Q2", "Q3"]
    items = []
    for mode, rounds in [("prefault10", 4), ("fresh4", 4), ("prefault1", 3)]:
        for r in range(1, rounds + 1):
            arms = list(att_arms)
            rng.shuffle(arms)
            for a in arms:
                items.append(("wiki4", mode, r, a))
    assert len(items) == 55
    return items, 34810533


def plan_exp3():
    rng = random.Random(34810534)
    items = []
    for case in GUARDS:
        for r in range(1, 4):
            arms = list(ARMS)
            rng.shuffle(arms)
            for a in arms:
                items.append((case, "service", r, a))
    assert len(items) == 72
    return items, 34810534


def execute(exp_name, plan_fn, out_tsv, env_json):
    items, seed = plan_fn()
    folds = load_expected_folds()
    env = environment(exp_name, seed)
    # 1 untimed warm-up child of S to ensure OS page cache has compressed input resident
    wiki4_b, wiki4_f = folds["wiki4"]
    _ = run_child(0, exp_name + "_warmup", "wiki4", "service", 0, "S", wiki4_b, wiki4_f)
    with out_tsv.open("w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=FIELDS, delimiter="\t")
        w.writeheader()
        for slot, (case, mode, round_id, arm) in enumerate(items, start=1):
            eb, ef = folds[case]
            pf = eb if mode.startswith("prefault") else None
            row = run_child(slot, exp_name, case, mode, round_id, arm, eb, ef, prefault_len=pf)
            w.writerow(row)
            f.flush()
            print(
                f"{exp_name} {slot:2d}/{len(items)} {case:7s} {mode:10s} r{round_id} {arm:2s} "
                f"api={row['api_ns']/1e6:7.1f}ms user={row['user_us']/1e3:6.1f}ms "
                f"sys={row['system_us']/1e3:5.1f}ms rss={row['rss_kib']/1024:5.1f}MiB "
                f"flt={row['minor']:6d} load={row['load1']:.2f}",
                flush=True,
            )
    env["end_utc"] = utc()
    env["loadavg_end"] = list(os.getloadavg())
    env["rows"] = len(items)
    env["tsv_sha256"] = digest(out_tsv)
    env_json.write_text(json.dumps(env, indent=2, sort_keys=True))


def main():
    p = argparse.ArgumentParser()
    p.add_argument("exps", nargs="+", choices=["exp1", "exp2", "exp3"])
    args = p.parse_args()
    RESULTS.mkdir(exist_ok=True, parents=True)
    mapping = {
        "exp1": (plan_exp1, RESULTS / "exp1_primary.tsv", RESULTS / "exp1_env.json"),
        "exp2": (plan_exp2, RESULTS / "exp2_attribution.tsv", RESULTS / "exp2_env.json"),
        "exp3": (plan_exp3, RESULTS / "exp3_guards.tsv", RESULTS / "exp3_env.json"),
    }
    for e in args.exps:
        fn, tsv, ej = mapping[e]
        execute(e, fn, tsv, ej)


if __name__ == "__main__":
    main()
