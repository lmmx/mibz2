"""Paired fresh-process screens. Run one batch at a time under an external advisory lock."""
import argparse
import csv
import fcntl
import hashlib
import os
import random
import subprocess
import tempfile
import time

from checks import C
from stage import OUT


def throttle():
    try:
        with open("/sys/fs/cgroup/cpu.stat") as f:
            return int(dict(line.split() for line in f)["throttled_usec"])
    except (FileNotFoundError, KeyError):
        return 0


def file_pin(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def cell(spec):
    path, threads, mode = spec.split("-")
    assert mode in ["api", "direct"]
    return C / (path + ".bz2"), C / (("wikidata" if path == "x4" else path) + ".raw"), int(threads), mode


def run(binary, data, expected, threads, exact):
    args = [binary, data, str(threads)]
    if exact:
        args.append(expected)
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        start = throttle()
        t0 = time.monotonic_ns()
        p = subprocess.Popen(args, stdout=out, stderr=err)
        _, status, u = os.wait4(p.pid, 0)
        wall = time.monotonic_ns() - t0
        blocked = throttle() - start
        p.returncode = os.waitstatus_to_exitcode(status)
        out.seek(0)
        err.seek(0)
        result = out.read().decode().strip().split("\t")
        notes = err.read().decode().strip().splitlines()
        if p.returncode or len(result) != 6 or result[0] != "ok":
            raise ValueError((args, p.returncode, result, notes[-3:]))
        api, consumed, length, cap, checksum = map(int, result[1:])
        assert length == expected.stat().st_size * (4 if data.stem == "x4" else 1)
        route = {k: 0 for k in ["placed", "tours", "steps", "fallbacks", "fallsteps", "active",
                                 "metered", "pages", "tape", "phase1", "phase2"]}
        if "route" in str(binary):
            route.update(dict(epochs=0, epoch_peak=0, reserve=0, literals=0, short=0, long=0,
                              long_bytes=0, copied=0, reopened=0))
        for line in notes:
            f = line.split("\t")
            if f[0] == "placed":
                assert length == int(f[2])
                route["placed"] += int(f[1])
            elif f[0] == "tour":
                route["tours"] += 1
                route["steps"] += int(f[1])
            elif f[0] == "fallback":
                route["fallbacks"] += 1
                route["fallsteps"] += int(f[1])
            elif f[0] == "b3":
                route["active"] += f[1] == "true"
            elif f[0] == "moves":
                keys = ["literals", "short", "long", "long_bytes", "copied", "reopened"]
                assert len(f) == len(keys) + 1
                for key, value in zip(keys, f[1:]):
                    route[key] += int(value)
            elif f[0] == "reserve":
                route["reserve"] = int(f[1])
            elif f[0] == "epoch":
                route["epochs"] += 1
                route["epoch_peak"] = max(route["epoch_peak"], int(f[1]))
            elif f[0] == "meter":
                route["metered"] += 1
                route["pages"] += int(f[2])
                route["tape"] += int(f[3])
                route["phase1"] += int(f[4])
                route["phase2"] += int(f[5])
            else:
                raise ValueError(line)
        route["combined"] = route["phase1"] + route["phase2"]
        return dict(api=api, consumed=consumed, wall=wall, usr=round(u.ru_utime * 1e9),
                    sys=round(u.ru_stime * 1e9), cpu=round((u.ru_utime + u.ru_stime) * 1e9),
                    rss=u.ru_maxrss, minflt=u.ru_minflt, majflt=u.ru_majflt,
                    nivcsw=u.ru_nivcsw, nvcsw=u.ru_nvcsw, throttled=blocked,
                    length=length, cap=cap, checksum=checksum, **route)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("spec", help="train-1-direct, hold-10-direct, x4-10-direct, x4-10-api, ...")
    ap.add_argument("arms", nargs="+")
    ap.add_argument("--instrument", choices=["plain", "meter", "route"], default="plain")
    ap.add_argument("--rounds", type=int, default=8)
    ap.add_argument("--seed", type=int, default=7482)
    ap.add_argument("--exact", action="store_true")
    ap.add_argument("--budget", type=int, required=True, help="CPU seconds remaining for this batch")
    ap.add_argument("--out", required=True)
    ap.add_argument("--lock", help="share the advisory lock for each order/reverse pair")
    ap.add_argument("--until", type=float, help="latest Unix time for another child")
    args = ap.parse_args()
    data, expected, threads, mode = cell(args.spec)
    binaries = {arm: OUT / f"{arm}-{mode}-{args.instrument}/run" for arm in args.arms}
    pins = {arm: file_pin(b) for arm, b in binaries.items()}
    rng = random.Random(args.seed)
    order = args.arms[:]
    rows = []
    fold = None
    lock = open(args.lock, "a") if args.lock else None
    with open(args.out, "x") as table:
        for r in range(args.rounds):
            if r % 2 == 0:
                if lock:
                    fcntl.flock(lock, fcntl.LOCK_EX)
                rng.shuffle(order)
            else:
                order.reverse()
            for pos, arm in enumerate(order):
                if args.until and time.time() >= args.until:
                    print("# stopped at UTC boundary", file=table)
                    raise SystemExit("time boundary")
                row = dict(spec=args.spec, build=args.instrument, exact=int(args.exact), arm=arm,
                           sha256=pins[arm], rep=r + 1, pos=pos + 1)
                try:
                    row.update(run(binaries[arm], data, expected, threads, args.exact))
                    if fold is None:
                        fold = row["checksum"]
                    assert fold == row["checksum"]
                except BaseException as exc:
                    print("# failed", row, str(exc), file=table, flush=True)
                    raise
                if not rows:
                    writer = csv.DictWriter(table, fieldnames=list(row), delimiter="\t", lineterminator="\n")
                    writer.writeheader()
                writer.writerow(row)
                table.flush()
                rows.append(row)
                cpu = sum(x["cpu"] for x in rows) * 1e-9
                print(r + 1, arm, row["api"] * 1e-6, round(cpu, 3), flush=True)
                if cpu >= args.budget and (r + 1, pos + 1) != (args.rounds, len(order)):
                    raise SystemExit("batch CPU stop")
            if lock and r % 2:
                fcntl.flock(lock, fcntl.LOCK_UN)
