# usage: harness.py SCRATCH ROUNDS OUT.json   (pass 41's harness plus a TLB-IPI delta per process)
import os, sys, time, json, random, subprocess

S, R, OUT = sys.argv[1], int(sys.argv[2]), sys.argv[3]
f = f"{S}/corp/pattern.bz2"
bins = {"base": f"{S}/tb/release/examples/ab", "head": f"{S}/th/release/examples/ab"}
envs = {"default": {}, "thr4M": {"MALLOC_MMAP_THRESHOLD_": "4194304"}}


def tlb():
    for line in open("/proc/interrupts"):
        if line.lstrip().startswith("TLB:"):
            return sum(int(x) for x in line.split()[1:] if x.isdigit())


rows = []
for r in range(R):
    order = [(a, e, t) for a in bins for e in envs for t in ("4", "8")]
    random.shuffle(order)
    for a, e, t in order:
        env = dict(os.environ)
        env.update(envs[e])
        i0 = tlb()
        t0 = time.perf_counter()
        p = subprocess.Popen(
            [bins[a], "child", "mibz2", t, f],
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        _, status, ru = os.wait4(p.pid, 0)
        w = time.perf_counter() - t0
        i1 = tlb()
        assert status == 0
        rows.append(
            dict(
                round=r,
                arm=a,
                env=e,
                T=int(t),
                wall=w,
                cpu=ru.ru_utime + ru.ru_stime,
                sys=ru.ru_stime,
                nvcsw=ru.ru_nvcsw,
                nivcsw=ru.ru_nivcsw,
                minflt=ru.ru_minflt,
                tlb=i1 - i0,
            )
        )
json.dump(rows, open(OUT, "w"))
