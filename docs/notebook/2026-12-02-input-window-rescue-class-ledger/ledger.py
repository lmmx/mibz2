import subprocess, sys, re, os, collections

# usage: ledger.py BIN T FILE REPS [env K=V]  -> per rep: mmap munmap | sizes of big munmaps
b, t, f, r = sys.argv[1:5]
env = dict(os.environ)
for kv in sys.argv[5:]:
    k, v = kv.split("=", 1)
    env[k] = v
for i in range(int(r)):
    p = subprocess.run(
        [
            "strace",
            "-f",
            "-qq",
            "-e",
            "trace=mmap,munmap",
            "-o",
            "/dev/stderr",
            b,
            "child",
            "mibz2",
            t,
            f,
        ],
        capture_output=True,
        text=True,
        env=env,
    )
    mm = re.findall(r"mmap\(\w+, (\d+)", p.stderr)
    mu = re.findall(r"munmap\(\w+, (\d+)", p.stderr)
    big = collections.Counter(int(x) >> 10 for x in mu if int(x) >= 131072)
    print(len(mm), len(mu), "| big munmap KiB:", dict(sorted(big.items())))
