import bz2, json, os, random, subprocess, sys

S = os.path.dirname(os.path.abspath(__file__))
D = os.path.join(S, "diff")
rng = random.Random(20261202)


def gen(i):
    kind = i % 6
    n = rng.choice([1, 2, 100, 5000, 70000, 300000, 900000, 2500000])
    if kind == 0:
        data = bytes(rng.getrandbits(8) for _ in range(min(n, 400000)))
    elif kind == 1:
        data = bytes(rng.choice(b"ab") for _ in range(n))
    elif kind == 2:
        w = [
            bytes(rng.choice(b"abcdefghij ") for _ in range(rng.randint(1, 9))) for _ in range(300)
        ]
        data = b" ".join(rng.choice(w) for _ in range(n // 5))
    elif kind == 3:
        data = (bytes(rng.getrandbits(8) for _ in range(rng.randint(1, 600))) * (n // 50 + 1))[:n]
    elif kind == 4:
        data = b"\0" * n
    else:
        data = bytearray()
        while len(data) < n:
            data += bytes([rng.getrandbits(8)]) * rng.randint(1, 300)
        data = bytes(data[:n])
    c = bytearray(bz2.compress(data, rng.choice([1, 5, 9])))
    outs = [bytes(c)]
    for _ in range(2):  # corrupted variants, keeping the header
        m = bytearray(c)
        for _ in range(rng.randint(1, 4)):
            p = rng.randrange(4, len(m))
            m[p] ^= 1 << rng.randrange(8)
        outs.append(bytes(m))
    if len(c) > 20:
        outs.append(bytes(c[: rng.randrange(10, len(c))]))
    return outs


def run(exe, t, f):
    env = dict(os.environ, AB_SHA256="1")
    p = subprocess.run(
        [exe, "child", "mibz2", str(t), f], capture_output=True, text=True, env=env, timeout=120
    )
    try:
        j = json.loads(p.stdout.strip().splitlines()[-1])
        return (
            j.get("sha256"),
            j.get("err_kind"),
            j.get("err_block"),
            j.get("out"),
            j.get("termination"),
        )
    except Exception as e:
        return ("parse-fail", p.returncode, p.stdout[-200:], p.stderr[-200:])


bad = total = 0
for i in range(int(sys.argv[1])):
    for v, blob in enumerate(gen(i)):
        f = os.path.join(D, f"c{i}_{v}.bz2")
        open(f, "wb").write(blob)
        for t in (1, 4):
            a, b = run(os.path.join(S, "ab-cand"), t, f), run(os.path.join(S, "ab-base"), t, f)
            total += 1
            if a != b:
                bad += 1
                print("MISMATCH", f, t, a, b, flush=True)
        os.remove(f)
print(f"compared {total}, mismatches {bad}")
