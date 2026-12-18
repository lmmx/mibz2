"""One fresh, fully charged public caller process per observation."""

import argparse
import csv
import datetime
import os
import random
import subprocess
import tempfile
import time
from pathlib import Path

from build import TARGET
from data import ARMS, GUARDS, LOGS, inputs, metadata

SEED = 0xC0570D1A
GROUPS = [("x4", 10, 10), ("x4", 4, 4), ("x1", 10, 4)] + [(n, 10, 4) for n in GUARDS]
FIELDS = ("utc name width round position arm length fold api_ns through_ns "
          "minor major utick stick elapsed_ns user_s sys_s rss_kib minflt majflt "
          "nvcsw nivcsw cgroup_usec throttled_usec").split()


def schedule(index, rounds):
    assert rounds % 2 == 0
    rng = random.Random(SEED + index)
    warm = ARMS.copy()
    rng.shuffle(warm)
    yield -1, warm
    for pair in range(rounds // 2):
        order = ARMS.copy()
        rng.shuffle(order)
        yield pair * 2, order
        yield pair * 2 + 1, order[::-1]


def cpu():
    path = Path("/sys/fs/cgroup/cpu.stat")
    if not path.exists():
        return (0, 0)
    data = dict(line.split() for line in path.read_text().splitlines())
    return int(data.get("usage_usec", 0)), int(data.get("throttled_usec", 0))


def run(name, width, arm, expected):
    packed, _ = inputs(name)
    argv = [TARGET / arm / "decode", str(width), packed]
    with tempfile.TemporaryFile() as f:
        prev = cpu()
        begin = time.monotonic_ns()
        with subprocess.Popen(argv, stdout=f) as child:
            pid, status, ru = os.wait4(child.pid, 0)
            elapsed = time.monotonic_ns() - begin
            child.returncode = os.waitstatus_to_exitcode(status)
            assert pid == child.pid and child.returncode == 0, (arm, name, status)
        extra = [x - y for x, y in zip(cpu(), prev)]
        f.seek(0)
        fields = list(map(int, f.read().split()))
        assert len(fields) == 8 and tuple(fields[:2]) == expected, (arm, name, fields)
    return fields + [elapsed, ru.ru_utime, ru.ru_stime, ru.ru_maxrss, ru.ru_minflt,
                     ru.ru_majflt, ru.ru_nvcsw, ru.ru_nivcsw] + extra


def trial_file(name, width):
    return LOGS / f"trial-{name}-{width}.tsv"


def run_group(index):
    name, width, rounds = GROUPS[index]
    expected = metadata([name])[name]
    print(name, width, datetime.datetime.now(datetime.timezone.utc).isoformat(), flush=True)
    with trial_file(name, width).open("x", newline="") as f:
        writer = csv.writer(f, delimiter="\t", lineterminator="\n")
        writer.writerow(FIELDS)
        for r, order in schedule(index, rounds):
            for pos, arm in enumerate(order):
                now = datetime.datetime.now(datetime.timezone.utc).isoformat()
                values = run(name, width, arm, expected)
                writer.writerow([now, name, width, r, pos, arm] + values)
                f.flush()
            print(name, width, "round", r, "done", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("group", nargs="*", type=int)
    args = parser.parse_args()
    for i in args.group or range(len(GROUPS)):
        run_group(i)
