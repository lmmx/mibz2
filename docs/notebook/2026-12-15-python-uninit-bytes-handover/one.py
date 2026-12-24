import sys, time, resource, hashlib, os

op, path, threads = sys.argv[1], sys.argv[2], int(sys.argv[3])
import mibz2

data = open(path, "rb").read() if op == "decompress" else None
base = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
t0 = time.perf_counter()
c0 = time.process_time()
if op == "decompress":
    out = mibz2.decompress(data, threads)
elif op == "open_read":
    with mibz2.open(path, threads=threads) as f:
        out = f.read()
elif op == "raw_read":
    with mibz2.BZ2Reader(path, threads=threads) as f:
        out = f.read()
elif op == "read_1m":
    h = 0
    with mibz2.open(path, threads=threads) as f:
        while b := f.read(1 << 20):
            h += len(b)
    out = b""
elif op == "lines":
    n = 0
    with mibz2.open(path, threads=threads) as f:
        for line in f:
            n += 1
    out = b""
w = time.perf_counter() - t0
c = time.process_time() - c0
rss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
print(
    f"{op} {threads} wall={w:.4f} cpu={c:.4f} rss_mib={rss / 1024:.1f} len={len(out)} sha={hashlib.sha256(out).hexdigest()[:12]}"
)
