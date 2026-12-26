"""Extract per-function Cachegrind totals (Ir, D1 misses, LL misses, mispredicts) for the kernel phases.
usage: python3 cgsum.py CGOUT [FUNC ...]     (prints one JSON line {func: {Ir, Dr, D1mr, DLmr, Dw, D1mw, DLmw, Bc, Bcm, Bi, Bim}})
"""
import json, re, subprocess, sys
f = sys.argv[1]
funcs = sys.argv[2:] or ["__memcpy_avx_unaligned_erms", "merge3", "merge2", "roots2", "roots", "dfs2", "dfs", "dfs_k", "merge"]
txt = subprocess.run(["cg_annotate", "--threshold=0", f], capture_output=True, text=True).stdout
sec = txt.split("Function:file summary", 1)[1].split("-- Annotated", 1)[0] if "Function:file summary" in txt else txt
names = ["Ir", "I1mr", "ILmr", "Dr", "D1mr", "DLmr", "Dw", "D1mw", "DLmw", "Bc", "Bcm", "Bi", "Bim"]
out = {}
for line in sec.splitlines():
    m = re.match(r"^\s*>\s*(.*?)\s+(?:spi_forest_kernel::)?(\w+):\s*$", line)
    if not m:
        continue
    fn = m.group(2)
    if fn not in funcs:
        continue
    nums = re.findall(r"([\d,]+)\s*(?:\([^)]*\))?", m.group(1))
    vals = [int(x.replace(",", "")) for x in nums if x.strip()]
    if len(vals) >= len(names):
        out[fn] = dict(zip(names, vals[:len(names)]))
print(json.dumps(out))
