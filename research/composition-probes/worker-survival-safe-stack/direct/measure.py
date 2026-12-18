"""Fresh process with whole-call, full-fold and wait4 ledgers."""
import argparse
import csv
import hashlib
import os
import random
import subprocess as sp
import tempfile
import time

from geometry import TMP
from fixtures import path, ref

FIELDS = """arm route corpus seed round order api_ns full_ns process_ns user_us sys_us
rss_kib minor major voluntary involuntary len fold affinity load1 cgroup_usage_us throttled_us
nr_throttled sha256""".split()


def pressure():
    with open("/sys/fs/cgroup/cpu.stat") as f:
        return {name: int(value) for name, value in (s.split() for s in f)}


def collect(exe, route, corpus):
    affinity = ",".join(map(str, sorted(os.sched_getaffinity(0))))
    before = pressure()
    start = time.monotonic_ns()
    # File-backed pipes avoid the historic wait4 deadlock on a large diagnostic.
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        child = sp.Popen([exe, route, path(corpus)], stdout=out, stderr=err)
        _, status, r = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        wall = time.monotonic_ns() - start
        after = pressure()
        if child.returncode:
            err.seek(0)
            raise RuntimeError((exe, child.returncode, err.read(1024)))
        out.seek(0)
        api, full, length, fold = map(int, out.read().split())
    return [api, full, wall, round(r.ru_utime * 1e6), round(r.ru_stime * 1e6),
            r.ru_maxrss, r.ru_minflt, r.ru_majflt, r.ru_nvcsw, r.ru_nivcsw, length, fold,
            affinity, os.getloadavg()[0], *[after[k] - before[k] for k in
                                           ("usage_usec", "throttled_usec", "nr_throttled")]]


def run(args):
    rng = random.Random(args.seed)
    sums = {}
    stages = {}
    for arm in args.arms:
        exe = TMP / arm / "worker"
        stages[arm] = exe, hashlib.sha256(exe.read_bytes()).hexdigest()
    with open(args.out, "x") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow(FIELDS)
        for name in args.data:
            file, copies = ref(name)
            for turn in range(1, args.rounds + 1):
                order = list(args.arms)
                rng.shuffle(order)
                for i, arm in enumerate(order):
                    exe, sha = stages[arm]
                    result = collect(exe, args.route, name)
                    writer.writerow([arm, args.route, name, args.seed, turn, i, *result, sha])
                    out.flush()
                    assert result[10] == file.stat().st_size * copies
                    assert result[11] == sums.setdefault(name, result[11]), result
                print(args.route, name, turn, flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--arms", nargs="+", required=True)
    p.add_argument("--data", nargs="+", required=True)
    p.add_argument("--route", required=True)
    p.add_argument("--seed", type=int, required=True)
    p.add_argument("--rounds", type=int, required=True)
    p.add_argument("--out", required=True)
    run(p.parse_args())
