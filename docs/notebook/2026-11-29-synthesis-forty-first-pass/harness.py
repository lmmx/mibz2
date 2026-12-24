import os, sys, time, json, random, statistics as st, subprocess

S = sys.argv[1]
R = int(sys.argv[2])
f = f"{S}/corp/pattern.bz2"
T = sys.argv[3] if len(sys.argv) > 3 else "4"
bins = {"base": f"{S}/tb/release/examples/ab", "head": f"{S}/th/release/examples/ab"}
envs = {"default": {}, "thr4M": {"MALLOC_MMAP_THRESHOLD_": "4194304"}}
rows = []
for r in range(R):
    order = [(a, e) for a in bins for e in envs]
    random.shuffle(order)
    for a, e in order:
        env = dict(os.environ)
        env.update(envs[e])
        t0 = time.perf_counter()
        p = subprocess.Popen(
            [bins[a], "child", "mibz2", T, f],
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        _, status, ru = os.wait4(p.pid, 0)
        w = time.perf_counter() - t0
        assert status == 0
        rows.append(
            dict(
                arm=a,
                env=e,
                wall=w,
                cpu=ru.ru_utime + ru.ru_stime,
                sys=ru.ru_stime,
                nvcsw=ru.ru_nvcsw,
                minflt=ru.ru_minflt,
            )
        )
json.dump(rows, open(f"{S}/rows_{T}.json", "w"))
import math


def gm_ratio(key, e):
    b = [x[key] for x in rows if x["arm"] == "base" and x["env"] == e]
    h = [x[key] for x in rows if x["arm"] == "head" and x["env"] == e]
    # bootstrap ratio of medians
    rs = []
    for _ in range(2000):
        rs.append(st.median(random.choices(h, k=len(h))) / st.median(random.choices(b, k=len(b))))
    rs.sort()
    return st.median(h) / st.median(b), rs[50], rs[1949], st.median(b), st.median(h)


for e in envs:
    for k in ["wall", "cpu", "sys", "nvcsw", "minflt"]:
        r, lo, hi, mb, mh = gm_ratio(k, e)
        print(f"{e:8s} {k:7s} base {mb:.4g} head {mh:.4g} ratio {r:.3f} [{lo:.3f},{hi:.3f}]")
