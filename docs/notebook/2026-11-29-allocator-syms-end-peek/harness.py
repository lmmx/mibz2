import os, sys, json, math, hashlib, subprocess, statistics as st

S = sys.argv[1]
n = int(sys.argv[2])
outp = sys.argv[3]
B = {"base": f"{S}/bin/bzcat-base", "cand": f"{S}/bin/bzcat-cand"}
CORP = ["m_small_200", "m_256k_200", "m_pbzip2_56", "s_text", "s_random"]
ALLOC = {"a": {}, "b": {"MALLOC_MMAP_THRESHOLD_": "131072"}}


def run(binp, t, corpus, env):
    e = dict(os.environ)
    e.update(env)
    fin = open(f"{S}/corp/{corpus}.bz2", "rb")
    fout = open(os.devnull, "wb")
    t0 = os.times().elapsed if hasattr(os.times(), "elapsed") else None
    import time

    w0 = time.perf_counter()
    p = subprocess.Popen([binp, str(t)], stdin=fin, stdout=fout, env=e)
    _, status, ru = os.wait4(p.pid, 0)
    w = time.perf_counter() - w0
    assert status == 0, (binp, corpus, status)
    return ru.ru_utime + ru.ru_stime, w, ru.ru_maxrss, ru.ru_minflt


# exactness once per build x corpus x alloc
for c in CORP:
    want = open(f"{S}/corp/{c}.sha").read().strip()
    for b, path in B.items():
        for a, env in ALLOC.items():
            e = dict(os.environ)
            e.update(env)
            d = subprocess.run(
                [path, "4"],
                stdin=open(f"{S}/corp/{c}.bz2", "rb"),
                capture_output=True,
                env=e,
                check=True,
            ).stdout
            assert hashlib.sha256(d).hexdigest() == want, (c, b, a)
print("exactness: all outputs byte-identical to bzip2 -dc", flush=True)
res = {}
for a, env in ALLOC.items():
    for c in CORP:
        for t in (1, 4):
            key = f"{a}|{c}|t{t}"
            run(B["base"], t, c, env)
            run(B["cand"], t, c, env)
            rows = []
            for r in range(n):
                order = ["base", "cand"] if r % 2 == 0 else ["cand", "base"]
                m = {b: run(B[b], t, c, env) for b in order}
                rows.append(m)
            res[key] = rows
            lr = [math.log(x["cand"][0] / x["base"][0]) for x in rows]
            mu = st.mean(lr)
            se = st.stdev(lr) / math.sqrt(n)
            rss = st.median(x["cand"][2] / x["base"][2] for x in rows)
            flt = (st.median(x["base"][3] for x in rows), st.median(x["cand"][3] for x in rows))
            print(
                f"{key:24s} cpu {math.exp(mu):.4f}  base_ms {1000 * st.median(x['base'][0] for x in rows):8.1f}  rss {rss:.4f}  minflt {flt[0]:.0f}->{flt[1]:.0f}",
                flush=True,
            )
json.dump(res, open(outp, "w"))
