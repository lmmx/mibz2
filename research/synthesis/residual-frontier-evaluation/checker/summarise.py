"""Summarise frontier census TSVs and apply the frozen rule (README section 5, Amendment 1).

python3 -I summarise.py frontier-heldout.tsv frontier-train.tsv
"""
import csv
import sys
from collections import defaultdict

CS = [2, 4, 8, 16, 64]
GUARD_V = 13_525_480


def load(path):
    rows = list(csv.DictReader(open(path), delimiter="\t"))
    per_c = defaultdict(lambda: defaultdict(int))
    blocks = {}
    for r in rows:
        c = int(r["c"])
        for k, v in r.items():
            if k in ("split", "block", "c"):
                continue
            per_c[c][k] += int(v)
        blocks[r["block"]] = (int(r["V"]), int(r["violations"]), int(r["words"]), int(r["n"]))
    V = sum(b[0] for b in blocks.values())
    bad = sum(b[1] for b in blocks.values())
    words = sum(b[2] for b in blocks.values())
    n = sum(b[3] for b in blocks.values())
    return per_c, V, bad, words, n, len(blocks), rows


def cost(t):
    return t["read_jumps"] + t["write_miss_4k"] + t["A"]


def table(name, per_c, V):
    print(f"## {name}: V = {V:,}")
    print("c\tA/V\tread_jumps/V\twrite_miss_4k/V\twrite_miss_32k/V\tE/V\tE32k/V\trounds\tdescents/V\twide_round_elems/V\tprocessed")
    for c in CS:
        t = per_c[c]
        e = cost(t)
        e32 = t["read_jumps"] + t["write_miss_32k"] + t["A"]
        print(f"{c}\t{t['A']/V:.4f}\t{t['read_jumps']/V:.4f}\t{t['write_miss_4k']/V:.4f}\t{t['write_miss_32k']/V:.4f}"
              f"\t{e/V:.4f}\t{e32/V:.4f}\t{t['rounds']}\t{t['descents']/V:.4f}\t{t['wide_round_elems']/V:.4f}\t{t['processed']}")


def per_block_range(rows, c):
    vals = []
    for r in rows:
        if int(r["c"]) != c:
            continue
        e = int(r["read_jumps"]) + int(r["write_miss_4k"]) + int(r["A"])
        vals.append(e / int(r["V"]))
    return min(vals), max(vals)


def main():
    held = load(sys.argv[1])
    train = load(sys.argv[2])
    for name, (per_c, V, bad, words, n, nb, _rows) in (("held-out", held), ("training", train)):
        print(f"{name}: blocks {nb}, n {n:,}, V {V:,}, word classes {words:,}, word-stability violations {bad}")
        for c in CS:
            if per_c[c]["processed"] != V:
                print(f"  WARNING c={c}: processed {per_c[c]['processed']} != V {V}")
    print()
    table("held-out", held[0], held[1])
    print()
    table("training", train[0], train[1])
    print()
    cstar = min(CS, key=lambda c: cost(train[0][c]) / train[1])
    V = held[1]
    rho = cost(held[0][cstar]) / V
    all_c = {c: cost(held[0][c]) / V for c in CS}
    lo, hi = per_block_range(held[6], cstar)
    print(f"guard: held-out sum V = {V:,} (frozen {GUARD_V:,}): {'OK' if V == GUARD_V else 'MISMATCH'}")
    print(f"c* (training minimum of E/V) = {cstar}")
    print(f"held-out rho = E_c*/V = {rho:.4f} (per block {lo:.4f}..{hi:.4f})")
    print("held-out E_c/V for every c: " + ", ".join(f"{c}: {all_c[c]:.4f}" for c in CS))
    if rho <= 0.25:
        verdict = "STREAMS"
    elif rho >= 0.6 and all(v >= 0.6 for v in all_c.values()):
        verdict = "OBSTRUCTION"
    else:
        verdict = "MARGINAL"
    print(f"verdict (frozen rule, applied once): {verdict}")


main()
