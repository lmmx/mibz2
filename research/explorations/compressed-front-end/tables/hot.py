"""usage: hot.py TRACE [lines]: a traced table builder by the parts of `build` (its `// ----` comments), or by its lines
(`sim annotate=1` and `addr2line -i`). The figures cover every traced block, so twelve tables with the usual two."""
import collections
import pathlib
import re
import subprocess
import sys

here = pathlib.Path(__file__).resolve().parent
target = here / "../../../../target"
exe = target / "cfe-tables/release/price"
out = subprocess.run([target / "cfe-sim/release/sim", sys.argv[1], "annotate=1"], capture_output=True, text=True, check=True).stdout
rows = re.findall(r"^ *([0-9a-f]+) +(\d+) +([\d.]+) +(\d+) [| ]  (.*)$", out, re.M)
at = [int(r[0], 16) for r in rows]
base = max(b for b in (0, 0x108000, 0x400000, 0x4000000) if b <= min(at))
text = subprocess.run(["addr2line", "-i", "-a", "-e", exe, *(hex(a - base) for a in at)], capture_output=True, text=True, check=True).stdout
frames = [x.split("\n") for x in re.split(r"^0x[0-9a-f]+\n", text, flags=re.M)[1:]]
parts = [(k + 1, l.strip().removeprefix("// ---- ")) for k, l in enumerate((here / "src/fast.rs").read_text().split("\n")) if "// ---- " in l]
sums = collections.defaultdict(lambda: [0, 0.0, 0, 0])
for r, f in zip(rows, frames):
    own = [int(re.sub(r"\D.*", "", x.split(":")[-1]) or 0) for x in f if "src/fast.rs:" in x]
    line = own[-1] if own else 0
    k = (own[0] if own else 0) if "lines" in sys.argv else max([p for p in parts if p[0] <= line], default=(0, "outside"))
    s, n = sums[k], int(r[1])
    s[0] += 1
    s[1] += n * float(r[2])
    s[2] += int(r[3])
    s[3] += n
print(" insts     runs    cycles  mispredicts")
for k, (c, y, m, n) in sorted(sums.items()):
    print(f"{c:6} {n:8} {y:9.0f} {m:6}  {k if isinstance(k, int) else k[1]}")
