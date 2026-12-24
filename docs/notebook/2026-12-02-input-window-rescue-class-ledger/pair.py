import os, sys, time, statistics as st, random, json

# usage: pair.py FILE T ROUNDS arm=bin ...
f, t, R = sys.argv[1], sys.argv[2], int(sys.argv[3])
arms = dict(a.split("=", 1) for a in sys.argv[4:])
res = {a: [] for a in arms}


def run(b):
    t0 = time.perf_counter()
    pid = os.fork()
    if pid == 0:
        fd = os.open("/dev/null", os.O_WRONLY)
        os.dup2(fd, 1)
        os.dup2(fd, 2)
        os.execv(b, [b, "child", "mibz2", t, f])
    _, status, ru = os.wait4(pid, 0)
    w = time.perf_counter() - t0
    assert status == 0
    return w * 1e3, ru.ru_nvcsw, ru.ru_maxrss, ru.ru_utime + ru.ru_stime


for a in arms:
    run(arms[a])  # warm
for r in range(R):
    order = list(arms)
    random.Random(r).shuffle(order)
    for a in order:
        res[a].append(run(arms[a]))
base = list(arms)[0]
for a in arms:
    w = [x[0] for x in res[a]]
    c = [x[1] for x in res[a]]
    m = [x[2] for x in res[a]]
    cpu = [x[3] * 1e3 for x in res[a]]
    rat = [x[0] / y[0] for x, y in zip(res[a], res[base])]
    rs = sorted(rat)
    print(
        f"{a:8s} wall med {st.median(w):7.2f} ms  ratio/base med {st.median(rat):.3f} [{rs[len(rs) // 10]:.3f},{rs[-1 - len(rs) // 10]:.3f}]  nvcsw {st.median(c):5.0f}  cpu {st.median(cpu):6.1f} ms  maxrss {st.median(m) / 1024:.1f} MiB"
    )
json.dump(res, open(os.environ.get("OUT", "/dev/null"), "w"))
