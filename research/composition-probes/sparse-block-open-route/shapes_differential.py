"""Hostile sparse blocks, whole and damaged, through each reader of two builds of `ab`.

shapes_differential.py STOCK CAND SHAPES.py SEED CASES. The stock build is the oracle for errors and
Python's bz2 for whole inputs' lengths. Prints every difference and exits 1 on one."""
import bz2, json, os, random, subprocess, sys, tempfile

stock, cand, shapes, seed, cases = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5])
rng = random.Random(seed)
ARMS = [("mibz2", 1), ("mibz2", 2), ("mibz2", 4), ("mibz2-inmem", 1), ("mibz2-inmem", 4), ("mibz2-mem", 4), ("mibz2-oneshot", 1)]


def go(ab, arm, t, path):
    p = subprocess.run([ab, "child", arm, str(t), path], capture_output=True, text=True)
    if p.returncode < 0:
        return ("signal", p.returncode)
    if not p.stdout.strip():
        return ("none", p.returncode, p.stderr[-200:])
    r = json.loads(p.stdout.strip().splitlines()[-1])
    return r["out"], r["hash"], r["err"], r["err_kind"], r["err_block"]


with tempfile.TemporaryDirectory() as d:
    made = os.path.join(d, "s.bz2")
    subprocess.check_call([sys.executable, shapes, made, str(seed), str(cases)])
    data, members = open(made, "rb").read(), []
    while data:
        z = bz2.BZ2Decompressor()
        n = len(z.decompress(data))
        members.append((data[: len(data) - len(z.unused_data)], n))
        data = z.unused_data
    bad = damaged = errors = 0
    for i in range(cases):
        picks = [rng.choice(members) for _ in range(rng.randrange(1, 5))]
        raw, n = b"".join(m for m, _ in picks), sum(n for _, n in picks)
        kind = rng.randrange(4)
        if kind:
            damaged += 1
            raw = bytearray(raw)
            if kind == 1:
                raw[rng.randrange(len(raw))] ^= 1 << rng.randrange(8)
            elif kind == 2:
                del raw[rng.randrange(1, len(raw)) :]
            else:
                at = rng.randrange(len(raw))
                raw[at : at + rng.randrange(1, 4)] = b""
        path = os.path.join(d, "x.bz2")
        open(path, "wb").write(bytes(raw))
        for arm, t in ARMS:
            a, b = go(stock, arm, t, path), go(cand, arm, t, path)
            errors += a[0] == "none" or bool(a[2])
            if a != b or (not kind and b[0] != n):
                bad += 1
                print("case", i, "kind", kind, arm, t, a, b)
    print(f"seed {seed}: {cases} inputs ({damaged} damaged), {len(ARMS)} readers, {errors} readings with errors, {bad} differences")
    sys.exit(bad > 0)
