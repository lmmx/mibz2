"""The frozen interference test (README.md). interfere.py AB AGGRESSOR OUT ROUNDS FILE..."""
import json, os, random, subprocess, sys, time

AB, AGG, OUT, N, FILES = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), sys.argv[5:]


def start(cpus, threads, path):
    return subprocess.Popen(["taskset", "-c", cpus, AB, "child", "mibz2", str(threads), path],
                            stdout=subprocess.PIPE, text=True)


def finish(p):
    line = p.stdout.read().strip().splitlines()[-1]
    _, status, ru = os.wait4(p.pid, 0)
    p.returncode = status
    assert status == 0, status
    r = json.loads(line)
    return dict(wall=r["wall"], cpu=r["cpu"], hash=r["hash"], rss_kb=r["rss_kb"], user=ru.ru_utime, sys=ru.ru_stime,
                minflt=ru.ru_minflt, nvcsw=ru.ru_nvcsw, nivcsw=ru.ru_nivcsw)


def cell(arm, path):
    aggs = []
    if arm in ("spin", "cap", "write"):
        aggs = [subprocess.Popen(["taskset", "-c", str(c), AGG, arm]) for c in (1, 2, 3)]
        time.sleep(0.25)
    try:
        if arm == "copies":
            return [finish(p) for p in [start(str(c), 1, path) for c in range(4)]]
        if arm == "t4":
            return [finish(start("0-3", 4, path))]
        return [finish(start("0", 1, path))]
    finally:
        for a in aggs:
            a.kill()
            a.wait()


rng = random.Random(20270101)
with open(OUT, "w") as out:
    for rnd in range(N):
        for path in FILES:
            arms = ["idle", "spin", "cap", "write", "copies", "t4"]
            rng.shuffle(arms)
            for arm in arms:
                for i, r in enumerate(cell(arm, path)):
                    out.write(json.dumps(dict(r, round=rnd, arm=arm, copy=i, file=os.path.basename(path))) + "\n")
        out.flush()
