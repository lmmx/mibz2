"""Compare table.tsv (this implementation) with reference-entrant.txt (entrant.txt at 9988f73a).

Frozen rule (README): cuts exact; efficiency to 6 decimals; wait%, tail%, extra% to the printed
digits. Other columns are reported as interpretations only.
"""
import sys

ref = {}
lines = open("reference-entrant.txt").read().split("\n")
head = lines[0].split()
sel_at = next(i for i, ln in enumerate(lines) if ln.startswith("fewest"))
for ln in lines[1:sel_at]:
    if not ln.strip():
        continue
    v = dict(zip(head, ln.split()))
    ref[(int(v["k"]), int(v["stride"]))] = v

mine = {}
mhead = None
for ln in open(sys.argv[1] if len(sys.argv) > 1 else "table.tsv"):
    f = ln.rstrip("\n").split("\t")
    if f[0] == "k":
        mhead = f
        continue
    if mhead is None or not f[0].isdigit():
        continue
    v = dict(zip(mhead, f))
    mine[(int(v["k"]), int(v["stride"]))] = v


def same(a, b):
    # equal to the printed precision of the reference value b
    if "." in b:
        d = len(b.split(".")[1])
        return round(float(a), d) == float(b) or f"{float(a):.{d}f}" == b
    return int(a) == int(b)


verdict = []
out = []
interp = {"probes": "probes", "maxwait": "maxW", "maxlane": "maxlane", "maxstack": "maxstack"}
for key in sorted(ref):
    r = ref[key]
    m = mine.get(key)
    if m is None:
        verdict.append(f"{key}: MISSING")
        continue
    bad = []
    for mk, rk in [("cuts", "cuts"), ("eff", "slots_eff"), ("wait%", "wait%"), ("tail%", "tail%"), ("extra%", "extra%")]:
        if not same(m[mk], r[rk]):
            bad.append(f"{rk} {m[mk]} vs {r[rk]}")
    extra = []
    for mk, rk in interp.items():
        extra.append(f"{rk}={'=' if same(m[mk], r[rk]) else m[mk] + '≠' + r[rk]}")
    fk = [c for c in ("foreign%", "long4%", "long8%", "long16%", "long32%") if same(m[c], r["foreign%"])]
    extra.append("foreign%:" + (",".join(fk) if fk else f"none ({r['foreign%']})"))
    out.append(f"{key[0]:>2} {key[1]:>4}  {'EXACT' if not bad else 'DISCREPANCY ' + '; '.join(bad)}   {' '.join(extra)}")
    if bad:
        verdict.append(f"{key}: " + "; ".join(bad))
print("\n".join(out))
print(f"\n{len(ref)} reference cells, {len(mine)} computed, {len(verdict)} discrepancies")
for v in verdict:
    print("  ", v)

# second reference table: the selected cell per lane count
shead = lines[sel_at + 1].split()
print("\nselected cells (second table):")
for ln in lines[sel_at + 2:]:
    if not ln.strip():
        continue
    r = dict(zip(shead, ln.split()))
    m = mine.get((int(r["k"]), int(r["stride"])))
    if m is None:
        print("  missing", r["k"], r["stride"])
        continue
    k = int(r["k"])
    checks = [
        ("rounds", m["rounds"], r["rounds"]),
        ("min_big", m["large_worst"], r["min_big"]),
        ("passed_big", m["large_ge90"], r["passed_big"]),
        ("of_big", m["large_n"], r["of_big"]),
        ("equal_reservation_bytes", str(k * int(m["maxlane"])), r["equal_reservation_bytes"]),
        ("crossbytes", m["foreign_bytes"], r["crossbytes"]),
    ]
    if "med_big" in m:
        checks.append(("med_big", m["med_big"], r["med_big"]))
    if "waits" in m:
        checks += [("waits", m["waits"], r["waits"]), ("tails", m["tails"], r["tails"])]
    print(f"  k={k:>2} stride={r['stride']:>4}: " + "  ".join(
        f"{n} {'=' if same(a, b) else a + '≠' + b}" for n, a, b in checks))
