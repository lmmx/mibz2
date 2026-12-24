import sys, time, resource, hashlib, statistics
import mibz2

path, t, reps = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
data = open(path, "rb").read()
ws, cs = [], []
for _ in range(reps):
    t0 = time.perf_counter()
    c0 = time.process_time()
    out = mibz2.decompress(data, t)
    ws.append(time.perf_counter() - t0)
    cs.append(time.process_time() - c0)
    if len(sys.argv) > 4:
        print(hashlib.sha256(out).hexdigest(), file=sys.stderr)
    del out
print(
    statistics.median(ws), statistics.median(cs), resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
)
