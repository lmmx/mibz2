"""Paired, interleaved fresh-process A/B of mibz2's Python whole-output delivery.

Usage: ab.py run OUT.jsonl ROUNDS ARM=PKGDIR ... -- CORPUS ...
       ab.py report OUT.jsonl BASE ARM [ARM ...]

Each measurement is a fresh interpreter importing `mibz2` from its arm's package directory
(PYTHONPATH), timing one operation (wall, process CPU) and reading its peak VmHWM. Rounds
interleave the arms, rotating their order each round. Every output's SHA-256 is recorded.
"""

import hashlib, json, os, random, statistics, subprocess, sys

OPS = {
    # whole-output deliveries (the change's paths)
    "decompress": "out = mibz2.decompress(open(p, 'rb').read(), t)",
    "open_read": "f = mibz2.open(p, threads=t); out = f.read(); f.close()",
    "reader_read": "f = mibz2.BZ2Reader(p, threads=t); out = f.read(); f.close()",
    # guards (paths the change must not slow)
    "open_read_1m": "f = mibz2.open(p, threads=t)\nb = []\nwhile c := f.read(1 << 20): b.append(c)\nout = b''.join(b); f.close()",
    "raw_readinto_1m": "f = mibz2.BZ2Reader(p, threads=t); m = bytearray(1 << 20); b = []\nwhile n := f.readinto(m): b.append(bytes(m[:n]))\nout = b''.join(b); f.close()",
    "open_lines": "f = mibz2.open(p, threads=t); h = hashlib.sha256(); n = 0\nfor l in f: h.update(l); n += len(l)\nout = None; f.close()",
}

CHILD = r"""
import sys, time, resource, hashlib, json
import mibz2
p, t, op = sys.argv[1], int(sys.argv[2]), sys.argv[3]
src = sys.argv[4]
pre = open(p, 'rb').read() if op == 'decompress' else None
r0 = resource.getrusage(resource.RUSAGE_SELF); w0 = time.perf_counter()
if op == 'decompress':
    out = mibz2.decompress(pre, t)
else:
    exec(src)
w1 = time.perf_counter(); r1 = resource.getrusage(resource.RUSAGE_SELF)
hwm = [int(l.split()[1]) for l in open('/proc/self/status') if l.startswith('VmHWM')][0] / 1024
if out is None:
    sha, n = h.hexdigest(), n
else:
    sha, n = hashlib.sha256(out).hexdigest(), len(out)
print(json.dumps(dict(wall=w1 - w0, cpu=(r1.ru_utime - r0.ru_utime) + (r1.ru_stime - r0.ru_stime), hwm=hwm, sha=sha, n=n)))
"""


def run(out, rounds, arms, corpora, cells):
    rng = random.Random(20261215)
    with open(out, "a") as fh:
        for r in range(rounds):
            for corpus, t, op in cells(corpora):
                order = list(arms)
                rng.shuffle(order)
                for arm, pkg in order:
                    env = dict(os.environ, PYTHONPATH=pkg)
                    res = subprocess.run([sys.executable, "-c", CHILD, corpus, str(t), op, OPS[op]],
                                         env=env, capture_output=True, text=True, check=True)
                    row = json.loads(res.stdout)
                    row.update(round=r, arm=arm, corpus=os.path.basename(corpus), t=t, op=op)
                    fh.write(json.dumps(row) + "\n")
                    fh.flush()


def default_cells(corpora):
    for corpus in corpora:
        for t in (1, 4):
            for op in OPS:
                yield corpus, t, op


def boot_ci(xs, n=4000, seed=1):
    rng = random.Random(seed)
    meds = sorted(statistics.median(rng.choices(xs, k=len(xs))) for _ in range(n))
    return meds[int(0.025 * n)], meds[int(0.975 * n) - 1]


def report(path, base, arms):
    rows = [json.loads(l) for l in open(path)]
    by = {}
    for r in rows:
        by[(r["corpus"], r["t"], r["op"], r["round"], r["arm"])] = r
    cells = sorted({(r["corpus"], r["t"], r["op"]) for r in rows})
    shas = {}
    for r in rows:
        shas.setdefault((r["corpus"], r["op"] == "open_lines"), set()).add(r["sha"])
    print("exactness:", "PASS" if all(len(v) == 1 for v in shas.values()) else f"FAIL {shas}")
    for arm in arms:
        print(f"\n== {arm} / {base}: median paired ratio [95% bootstrap CI]")
        for c in cells:
            rs = sorted({k[3] for k in by if k[:3] == c})
            line = [f"{c[0]:<16} t={c[1]} {c[2]:<16}"]
            for m in ("wall", "cpu", "hwm"):
                xs = [by[c + (r, arm)][m] / by[c + (r, base)][m] for r in rs if c + (r, arm) in by and c + (r, base) in by]
                if not xs:
                    continue
                lo, hi = boot_ci(xs)
                line.append(f"{m} {statistics.median(xs):.4f} [{lo:.4f}, {hi:.4f}]")
            mb = statistics.median(by[c + (r, base)]["hwm"] for r in rs)
            ma = statistics.median(by[c + (r, arm)]["hwm"] for r in rs)
            line.append(f"hwm MiB {mb:.0f}->{ma:.0f} (n={len(rs)})")
            print("  ".join(line))


if __name__ == "__main__":
    if sys.argv[1] == "run":
        out, rounds = sys.argv[2], int(sys.argv[3])
        i = sys.argv.index("--")
        arms = [a.split("=", 1) for a in sys.argv[4:i]]
        run(out, rounds, arms, sys.argv[i + 1:], default_cells)
    else:
        report(sys.argv[2], sys.argv[3], sys.argv[4:])
