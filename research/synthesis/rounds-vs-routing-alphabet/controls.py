"""Controlled inputs for T1, separating the routing alphabet rho from log n.

Usage: python3 -I controls.py ROUNDS_EXE TEXT_DIR OUT_DIR

TEXT_DIR holds decoded Wikidata block texts (rounds decode). Writes OUT_DIR/controls.csv and
OUT_DIR/controls_trace.csv with the same columns as the Wikidata census. Experiments:

- wiki-prefix:  cyclic prefixes of four decoded blocks, n = 2^10 .. 2^19 and the whole block,
                original byte order and 3 random relabellings of the bytes (seeded);
- wiki-proj:    the four whole blocks projected to k letters (byte value mod k, k = 2, 4, 8,
                16, 32, 64), which lowers q and so rho at fixed n;
- random:       i.i.d. uniform texts over q = 2, 4, 16, 64, 256 letters, n = 2^10 .. 2^19;
- fibonacci:    Fibonacci words (rho = 2), lengths F_14 .. F_29;
- binary-Lk:    ChatGPT's 17:24Z column L_k = 10 (1^{2k}00)(1^{2k-2}00)...(1^2 00), rho = 2,
                n = (k+1)(k+2) (largest-first needs at least k - 1 rounds);
- depth-Dk:     the 16:36Z column a_{s(0)}^2 ... a_{s(k-1)}^2 $, s = (0 1)(2 3)..., rho grows with k,
                n = 2k + 1, every schedule n - 1 moves.
"""

import os
import random
import subprocess
import sys


def run_column(exe, L, name, out, trace, tmp):
    path = os.path.join(tmp, name)
    with open(path, "wb") as f:
        f.write(bytes(L))
    tr = path + ".trace"
    res = subprocess.run([exe, "column", path, tr], capture_output=True, text=True)
    if res.returncode != 0:
        print("skip", name, res.stderr.strip(), file=sys.stderr)
        return
    row = res.stdout.splitlines()[1]
    out.write(row.replace(path, name, 1) + "\n")
    for line in open(tr).read().splitlines()[1:]:
        trace.write(line.replace(path, name, 1) + "\n")
    os.remove(path)
    os.remove(tr)


def run_text(exe, T, name, sizes, perms, seed, out_path, trace_path, tmp):
    path = os.path.join(tmp, name)
    with open(path, "wb") as f:
        f.write(bytes(T))
    subprocess.run([exe, "text", path, ",".join(map(str, sizes)), str(perms), str(seed), out_path,
                    trace_path], check=True, stderr=subprocess.DEVNULL)
    os.remove(path)


def fib_word(n):
    a, b = "a", "ab"
    while len(b) < n:
        a, b = b, b + a
    return b


def main():
    exe, text_dir, out_dir = sys.argv[1:4]
    os.makedirs(out_dir, exist_ok=True)
    tmp = os.path.join(out_dir, "tmp")
    os.makedirs(tmp, exist_ok=True)
    out_path = os.path.join(out_dir, "controls.csv")
    trace_path = os.path.join(out_dir, "controls_trace.csv")
    head = subprocess.run([exe, "header"], capture_output=True, text=True, check=True).stdout
    with open(out_path, "w") as f:
        f.write(head.splitlines()[0] + "\n" if head else "")
    with open(trace_path, "w") as f:
        f.write("source,block,variant,round,m,d,segments,eligible,taken,exact_taken,removed,rho,fallback\n")
    sizes = [2 ** j for j in range(10, 20)]
    texts = sorted(os.listdir(text_dir))
    for t in texts:
        T = open(os.path.join(text_dir, t), "rb").read()
        run_text(exe, T, "wiki-prefix:" + t, sizes + [len(T)], 3, 20261208, out_path, trace_path, tmp)
        print("prefix", t, file=sys.stderr)
        for k in (2, 4, 8, 16, 32, 64):
            P = bytes(c % k for c in T)
            run_text(exe, P, f"wiki-proj{k}:" + t, [len(P)], 0, 1, out_path, trace_path, tmp)
        print("proj", t, file=sys.stderr)
    rng = random.Random(20261208)
    for q in (2, 4, 16, 64, 256):
        for n in sizes:
            T = bytes(rng.randrange(q) for _ in range(n))
            run_text(exe, T, f"random-q{q}-n{n}", [n], 0, 1, out_path, trace_path, tmp)
        print("random", q, file=sys.stderr)
    fibs = [1, 2]
    while fibs[-1] < 600000:
        fibs.append(fibs[-1] + fibs[-2])
    F = fib_word(fibs[-1]).encode()
    run_text(exe, F, "fibonacci", [x for x in fibs if 300 <= x <= len(F)], 0, 1, out_path, trace_path, tmp)
    print("fibonacci", file=sys.stderr)
    with open(out_path, "a") as out, open(trace_path, "a") as trace:
        for k in (4, 8, 16, 32, 64, 128, 256, 512):
            L = [1, 0]
            for j in range(k, 0, -1):
                L += [1] * (2 * j) + [0, 0]
            run_column(exe, L, f"binary-Lk-k{k}", out, trace, tmp)
        print("Lk", file=sys.stderr)
        for k in (4, 8, 16, 32, 64, 128, 252):
            sigma = [j ^ 1 for j in range(k)]
            L = []
            for j in range(k):
                L += [sigma[j] + 1] * 2
            L.append(0)
            run_column(exe, L, f"depth-Dk-k{k}", out, trace, tmp)
        print("Dk", file=sys.stderr)
    os.rmdir(tmp)


if __name__ == "__main__":
    main()
