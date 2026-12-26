"""Top source lines of kernel/src/main.rs by mispredicts from `cg_annotate --show=Bcm,Ir,D1mr,DLmr` (stdin)."""
import re, sys
rows, cur = [], None
num = r"([\d,]+|\.)\s+(?:\([\s\d.]+%\)\s+)?"
pat = re.compile(r"^\s*" + num * 4 + r"(.*)$")
for line in sys.stdin:
    if line.startswith("-- Annotated source file:"):
        cur = line.split(":", 1)[1].strip(); continue
    if cur is None or not cur.endswith("main.rs"):
        continue
    m = pat.match(line)
    if not m:
        continue
    v = [0 if g == "." else int(g.replace(",", "")) for g in m.groups()[:4]]
    rows.append((v[0], v[1], v[2], v[3], m.group(5).strip()[:120]))
tot = sum(r[0] for r in rows) or 1
print(f"main.rs lines: total Bcm {tot}")
print(f"{'Bcm':>9} {'share':>6} {'Ir':>10} {'D1mr':>8} {'DLmr':>8}  source")
for b, ir, d, l, src in sorted(rows, reverse=True)[:30]:
    print(f"{b:9d} {100*b/tot:5.1f}% {ir:10d} {d:8d} {l:8d}  {src}")
