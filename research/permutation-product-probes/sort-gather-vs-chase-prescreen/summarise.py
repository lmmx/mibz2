"""Summarise raw TSV runs under the frozen rules (registration.md §3-§4).

Usage: python3 -I summarise.py data/run1.tsv [data/retry.tsv]
A (method, size) cell is VALID if its thread-CPU max/min over rounds is <= 1.25. A VOID cell in the
first file is replaced by the same cell from the retry file (one retry); still VOID stays VOID.
"""
import statistics
import sys
from collections import defaultdict

LIMIT = 1.25
OPEN_M = 116_600


def load(path):
    cells = defaultdict(list)
    with open(path) as f:
        next(f)
        for line in f:
            m, meth, rnd, reps, cpu, wall, exact = line.rstrip("\n").split("\t")
            if exact != "true":
                raise SystemExit(f"inexact row in {path}: {line!r}")
            n = int(m) * int(reps)
            cells[(int(m), meth)].append((int(cpu) / n, int(wall) / n))
    return cells


def stat(rows):
    cpu = [c for c, _ in rows]
    wall = [w for _, w in rows]
    ratio = max(cpu) / min(cpu) if min(cpu) > 0 else float("inf")
    return {
        "cpu": statistics.median(cpu), "cpu_min": min(cpu), "cpu_max": max(cpu),
        "wall": statistics.median(wall), "ratio": ratio, "valid": ratio <= LIMIT, "n": len(rows),
    }


def main():
    first = load(sys.argv[1])
    retry = load(sys.argv[2]) if len(sys.argv) > 2 else {}
    table = {}
    for key, rows in first.items():
        s = stat(rows)
        s["source"] = "run1"
        if not s["valid"] and key in retry:
            s = stat(retry[key])
            s["source"] = "retry"
        table[key] = s
    sizes = sorted({m for m, _ in table})
    methods = []
    for _, meth in first:
        if meth not in methods:
            methods.append(meth)
    print("| m | " + " | ".join(methods) + " |")
    print("|---:|" + "---:|" * len(methods))
    for m in sizes:
        cells = []
        for meth in methods:
            s = table.get((m, meth))
            if s is None:
                cells.append("-")
                continue
            mark = "" if s["valid"] else " VOID"
            cells.append(f"{s['cpu']:.2f}{mark}")
        print(f"| {m:,} | " + " | ".join(cells) + " |")
    print()
    print("Cell validity (thread-CPU max/min, source):")
    for m in sizes:
        bad = [(meth, table[(m, meth)]) for meth in methods if (m, meth) in table and not table[(m, meth)]["valid"]]
        retried = [meth for meth in methods if (m, meth) in table and table[(m, meth)]["source"] == "retry"]
        print(f"  m={m:,}: void={[f'{k}:{s['ratio']:.3f}' for k, s in bad]} retried={retried}")
    print()
    # Decision (§4).
    t4 = table[(OPEN_M, "chase-4-full")]
    cands = {k: table[(OPEN_M, k)] for k in ("wyllie", "isr", "sort-floor")}
    best = min(cands, key=lambda k: cands[k]["cpu"])
    s_star = cands[best]["cpu"]
    print(f"T4 (chase-4-full, m={OPEN_M:,}) = {t4['cpu']:.3f} ns/elt (valid={t4['valid']})")
    print(f"S* = {best} {s_star:.3f} ns/elt (valid={cands[best]['valid']}); S*/T4 = {s_star / t4['cpu']:.3f}")
    all_valid = t4["valid"] and all(c["valid"] for c in cands.values())
    verdict = "STOP (scoped)" if s_star >= t4["cpu"] else "PASS (diagnostic)"
    print(f"Verdict: {verdict}{'' if all_valid else ' [decision cells not all VALID]'}")
    print()
    print("Crossover: first size where isr or sort-floor < chase-4-full:")
    for meth in ("isr", "sort-floor", "wyllie"):
        hit = [m for m in sizes if table[(m, meth)]["cpu"] < table[(m, "chase-4-full")]["cpu"]]
        print(f"  {meth}: {hit[0] if hit else 'none in measured range'}")
    print()
    print("Best chase per size (full) and gain over K=4:")
    for m in sizes:
        ks = {k: table[(m, f"chase-{k}-full")]["cpu"] for k in (4, 16, 64, 256)}
        kb = min(ks, key=ks.get)
        print(f"  m={m:,}: best K={kb} {ks[kb]:.2f} ns/elt; chase-4-full/best = {ks[4] / ks[kb]:.3f}; "
              f"chase-1/chase-4-full = {table[(m, 'chase-1')]['cpu'] / ks[4]:.3f}")


if __name__ == "__main__":
    main()
