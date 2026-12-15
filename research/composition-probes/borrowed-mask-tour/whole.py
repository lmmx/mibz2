"""Fresh-process whole-Vec trials. Return time and whole-process CPU separately."""

import argparse
import hashlib
import os
import random
import statistics
import subprocess
from pathlib import Path

here = Path(__file__).resolve().parent
target = here.parents[2] / "target/borrowed-mask-tour"
parser = argparse.ArgumentParser()
parser.add_argument("label")
parser.add_argument("modes", nargs="+")
parser.add_argument("--threads", type=int, default=3)
parser.add_argument("--cpus", default="0,2,4")
parser.add_argument("--rounds", type=int, default=12)
parser.add_argument("--part", default="train")
parser.add_argument("--build", default="packet")
parser.add_argument("--pages", action="store_true")
parser.add_argument("--slim", action="store_true")
parser.add_argument("--seed", type=int, default=3429)
p = parser.parse_args()
raw = target / (p.part + ".raw")
src = target / (p.part + ".bz2")
runs = {m: [] for m in p.modes}
r = random.Random(p.seed)
ref = p.modes[0]
hashes = {}
results = Path(os.environ.get("BORROWED_RESULTS", here / "data"))
with (results / (p.label + ".tsv")).open("x") as out:
    columns = "part threads cpus round arm wall_ns process_us hwm_kib minflt nvcsw nivcsw bytes pool sha256"
    if p.pages:
        columns += " user_us system_us"
    print(columns.replace(" ", "\t"), file=out)
    for i in range(-1, p.rounds):
        if i < 0 or i % 2 == 0:
            order = p.modes[:]
            r.shuffle(order)
        else:
            order.reverse()
        for mode in order:
            execute = mode.removesuffix("H") if p.pages else mode
            env = os.environ.copy()
            if p.pages:
                env.pop("GLIBC_TUNABLES", None)
                if mode.endswith("H"):
                    env["GLIBC_TUNABLES"] = "glibc.malloc.hugetlb=1"
            binary = target / ("stock" if execute == "plain" else p.build) / "api"
            if p.slim:
                binary = target / ("slim-" + execute)
            if binary not in hashes:
                hashes[binary] = hashlib.sha256(binary.read_bytes()).hexdigest()
            count = (
                int(execute[1])
                if execute.startswith(("d", "o2c", "o3c"))
                else p.threads
            )
            cmd = [
                "taskset",
                "-c",
                p.cpus,
                binary,
                src,
                str(count),
                "stream" if execute == "plain" else execute,
            ]
            if i < 0:
                cmd.append(raw)
            child = subprocess.Popen(cmd, env=env, stdout=subprocess.PIPE, text=True)
            result = child.stdout.read()
            _, status, usage = os.wait4(child.pid, 0)
            child.returncode = os.waitstatus_to_exitcode(status)
            child.stdout.close()
            assert child.returncode == 0, (cmd, child.returncode)
            wall, n, pool = result.split()
            assert int(n) == raw.stat().st_size
            cpu = round((usage.ru_utime + usage.ru_stime) * 1e6)
            if i < 0:
                print(mode, n, pool, flush=True)
                continue
            times = (
                [round(usage.ru_utime * 1e6), round(usage.ru_stime * 1e6)]
                if p.pages
                else []
            )
            print(
                p.part,
                count,
                p.cpus,
                i,
                mode,
                wall,
                cpu,
                usage.ru_maxrss,
                usage.ru_minflt,
                usage.ru_nvcsw,
                usage.ru_nivcsw,
                n,
                pool,
                hashes[binary],
                *times,
                sep="\t",
                file=out,
                flush=True,
            )
            runs[mode].append((int(wall), cpu, usage.ru_maxrss))
    for m, v in runs.items():
        print(m, "medians", *[statistics.median(a) for a in zip(*v)])
        for j, label in enumerate(["wall", "cpu", "rss"]):
            q = [a[j] / b[j] for a, b in zip(v, runs[ref])]
            print(m, label, statistics.median(q), sum(t < 1 for t in q), len(q))
