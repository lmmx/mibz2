"""Context only: the stock decoder at four threads on CPUs 0-3, twelve runs after one warm run."""
import os, resource, subprocess, sys, time
exe, corpus = sys.argv[1], sys.argv[2]
print("run,wall_ns,cpu_ns")
for r in range(13):
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    with open(corpus, "rb") as f, open(os.devnull, "wb") as null:
        t = time.monotonic_ns()
        subprocess.run(["taskset", "-c", "0-3", exe, "4"], stdin=f, stdout=null, check=True)
        wall = time.monotonic_ns() - t
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    cpu = (after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime) * 1e9
    print(f"{r},{wall},{int(cpu)}", flush=True)
