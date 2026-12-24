import os, sys, time, random, statistics as st, subprocess, json

S = sys.argv[1]
R = int(sys.argv[2])
T = sys.argv[3]
corp = sys.argv[4]
b = f"{S}/tb/release/examples/ab"
f = f"{S}/corp/{corp}.bz2"
envs = {"default": {}, "fixed128K": {"MALLOC_MMAP_THRESHOLD_": "131072"}}
rows = []
for r in range(R):
    o = list(envs)
    random.shuffle(o)
    for e in o:
        env = dict(os.environ)
        env.update(envs[e])
        t0 = time.perf_counter()
        p = subprocess.Popen(
            [b, "child", "mibz2", T, f],
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        _, s, ru = os.wait4(p.pid, 0)
        w = time.perf_counter() - t0
        assert s == 0
        rows.append(
            dict(
                env=e, wall=w, cpu=ru.ru_utime + ru.ru_stime, nvcsw=ru.ru_nvcsw, minflt=ru.ru_minflt
            )
        )
json.dump(rows, open(f"{S}/fixed_{corp}_{T}.json", "w"))
for k in ["wall", "cpu", "nvcsw", "minflt"]:
    d = [x[k] for x in rows if x["env"] == "default"]
    h = [x[k] for x in rows if x["env"] == "fixed128K"]
    rs = sorted(
        st.median(random.choices(h, k=len(h))) / st.median(random.choices(d, k=len(d)))
        for _ in range(2000)
    )
    print(
        f"{corp} T{T} {k:6s} default {st.median(d):.4g} fixed128K {st.median(h):.4g} ratio {st.median(h) / st.median(d):.3f} [{rs[50]:.3f},{rs[1949]:.3f}]"
    )
