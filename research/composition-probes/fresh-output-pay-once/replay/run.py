"""One common address map for the four window traces, then named arms. Needs numpy.

    python3 run.py DIR            rewrite DIR/wN.bin to DIR/cN.bin, once
    python3 run.py DIR ARM[@W] ... replay the arms on W workers (default ten), two at a time

DIR holds what trace.sh made: wN.bin (records), wN.reg (addresses in the traced run) and nN.reg (the same list from a native
run, with the source line of each allocation).
"""
import concurrent.futures as cf, os, re, subprocess, sys

SITES = {"syms": "block.rs:732", "rle": "runs/ranks.rs:342", "strips": "runs/ranks.rs:348", "edges": "open.rs:76", "tape": "program.rs:11"}
HOME = {n: 0x10_0000_0000 + (i << 28) for i, n in enumerate(SITES)}  # where every window's region goes
SPAN = 16 << 20
OUT = 0x20_0000_0000


def common(d):
    import numpy as np

    for w in range(4):
        if os.path.exists(f"{d}/c{w}.bin"):
            continue
        at = [x.split()[1:3] for x in open(f"{d}/w{w}.reg")]
        name = [(x.split() + [""])[3] if len(x.split()) > 3 else "" for x in open(f"{d}/n{w}.reg")]
        assert len(at) == len(name), (w, len(at), len(name))
        a = np.fromfile(f"{d}/w{w}.bin", dtype=np.uint64)
        l, bit = (a >> np.uint64(2)).astype(np.int64), a & np.uint64(3)
        new, size, used = l.copy(), {}, {}
        for (x, y), s in zip(at, name):
            lo, hi = int(x, 16) >> 6, (int(y, 16) >> 6) + 1
            n = "dst" if hi - lo > 200000 else next((n for n, k in SITES.items() if k in s.split("<")[0]), None)
            if n:
                m = (l >= lo) & (l < hi)
                new[m] = l[m] - lo + ((OUT if n == "dst" else HOME[n]) >> 6)
                size[n], used[n] = max(size.get(n, 0), (hi - lo) * 64), int(m.sum())
        ((new.astype(np.uint64) << np.uint64(2)) | bit).tofile(f"{d}/c{w}.bin")
        print(w, len(a), "records;", {n: f"{v >> 10} KiB, {used[n]} records" for n, v in size.items()})


def host(**k):
    return ",".join(f"{HOME[n]:x}:{HOME[n] + SPAN:x}:{off:x}" for n, off in k.items())


K = 1 << 10
ARMS = {
    "shipped": {},
    "no-output": {"NOOUT": "1"},
    "host-edges": {"HOST": host(edges=16 * K)},
    "host-rle": {"HOST": host(rle=16 * K)},
    "host-tape": {"HOST": host(tape=560 * K)},
    # links then tape at the end would collide: the tape is written from the links
    "host-rle-syms": {"HOST": host(rle=16 * K, syms=760 * K)},
    "host-edges-syms": {"HOST": host(edges=16 * K, syms=600 * K)},
    "host-edges-lag1": {"HOST": host(edges=16 * K), "LAG": "1"},
    "host-edges-lag4": {"HOST": host(edges=16 * K), "LAG": "4"},
    "global-4k": {"GLOB": "1"},
    "global-64k": {"GLOB": "1", "HUGE": "10"},
    "global-2m": {"GLOB": "1", "HUGE": "15"},
}
for a in list(ARMS):
    ARMS[a + "/random"] = {**ARMS[a], "POL": "1"}


def run(d, name):
    arm, w = (name.split("@") + ["10"])[:2]
    w = int(w)
    files = [f"{d}/c{i % 4}.bin:{OUT:x}:{OUT + (32 << 20):x}" for i in range(w)]
    r = subprocess.run([f"{d}/replay", *files], env={**os.environ, **ARMS[arm]}, capture_output=True, text=True, check=True)
    return name, r.stdout.strip()


if __name__ == "__main__":
    d = sys.argv[1]
    common(d)
    with cf.ThreadPoolExecutor(2) as ex:
        for arm, line in ex.map(lambda a: run(d, a), sys.argv[2:]):
            print(f"{arm:22} {line}", flush=True)
