"""RLE1-dense valid-stream differential: original bytes -> libbzip2 (Python bz2) -> mibz2 bzcat.
Decision rule (written before data): any byte mismatch or nonzero exit on a stream libbzip2
wrote is a FAIL; otherwise PASS for the covered shapes. Coverage is counted, not inferred."""

import bz2, hashlib, os, random, subprocess, sys, json

BZCAT, OUT, SEED, N = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
rng = random.Random(SEED)


def gen(kind, size):
    b = bytearray()
    alpha = rng.choice([2, 4, 16, 64, 256])
    base = rng.randrange(256)
    while len(b) < size:
        r = rng.random()
        if kind == "runs":  # runs of 4..600 at every gap 0..70
            gap = rng.randrange(0, 71)
            b += bytes((base + rng.randrange(alpha)) % 256 for _ in range(gap))
            c = (base + rng.randrange(alpha)) % 256
            L = (
                rng.choice([4, 5, 8, 9, 255, 256, 259, 260, 263, 510, 511])
                if r < 0.3
                else rng.randrange(4, 600)
            )
            b += bytes([c]) * L
        elif kind == "selfcount":  # run length 4+c, so the count byte equals c
            c = rng.randrange(0, 252)
            b += bytes([c]) * (4 + c)
            b += bytes([rng.randrange(256)]) * rng.randrange(0, 3)
        elif kind == "edge":  # exactly 3 / 4 equal bytes, alternating, block-end runs
            c = rng.randrange(256)
            b += bytes([c]) * rng.choice([1, 2, 3, 4, 3, 4])
        else:  # long literal stretch then dense runs (window phases)
            b += os.urandom(rng.randrange(0, 200))
            b += bytes([rng.randrange(256)]) * rng.randrange(4, 300)
    return bytes(b[:size])


stats = {"cases": 0, "pass": 0, "fail": 0, "bytes": 0, "kinds": {}}
fails = []
for t in range(N):
    kind = rng.choice(["runs", "selfcount", "edge", "mixed"])
    size = rng.choice(
        [rng.randrange(1, 4000), rng.randrange(4000, 400_000), rng.randrange(400_000, 2_500_000)]
    )
    data = gen(kind, size)
    level = rng.randrange(1, 10)
    comp = bz2.compress(data, level)
    for threads, simd in ((1, "on"), (4, "on"), (2, "on"), (4, "off")):
        env = dict(os.environ, BUNZIP_SIMD=simd)
        p = subprocess.run([BZCAT, str(threads)], input=comp, capture_output=True, env=env)
        stats["cases"] += 1
        stats["kinds"][kind] = stats["kinds"].get(kind, 0) + 1
        if p.returncode == 0 and p.stdout == data:
            stats["pass"] += 1
        else:
            stats["fail"] += 1
            path = os.path.join(OUT, f"fail-{t}-{threads}-{simd}.bz2")
            open(path, "wb").write(comp)
            fails.append(
                {
                    "t": t,
                    "kind": kind,
                    "level": level,
                    "threads": threads,
                    "simd": simd,
                    "rc": p.returncode,
                    "err": p.stderr[-300:].decode(errors="replace"),
                    "path": path,
                }
            )
    stats["bytes"] += len(data)
stats["fails"] = fails
print(json.dumps(stats, indent=1))
