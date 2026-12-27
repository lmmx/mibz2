"""Executions of each path of a fused turn on the block that is priced: paths.py ANN PROGRAM TURN"""
import re, subprocess, sys, collections
ann, prog, turn = sys.argv[1:4]
nm = [(int(l.split()[0], 16), l.split()[2]) for l in subprocess.run(["nm", "-n", prog], capture_output=True, text=True).stdout.splitlines() if len(l.split()) == 3]
S = dict((n, a) for a, n in nm)
rows = {}
for l in open(ann):
    m = re.match(r"\s*([0-9a-f]+)\s+(\d+)\s+([\d.]+)\s+(\d+)\s+(\d+)\s\S?\s+(.*)$", l)
    if m: rows[int(m[1], 16)] = (int(m[2]), float(m[3]), int(m[4]), int(m[5]), m[6])
base = 0x108000 if min(rows) > 0x100000 else 0
base = 0x100000 if False else base
def rng(a, b): return {k - base: v for k, v in rows.items() if a <= k - base < b}
f, mid = S["cfe_fuse_" + turn], S["cfe_mid_" + turn]
end = min(a for a, n in nm if a > mid)
hot, cold = rng(f, mid), rng(mid, end)
print("turns", max(v[0] for v in hot.values()))
print("instructions of the main path run", sum(v[0] for v in hot.values()), "of the turn's rare paths", sum(v[0] for v in cold.values()))
c = collections.Counter()
for k, v in cold.items():
    t = v[4]
    if t.startswith("neg ebx"): c["run ends"] += v[0]
    if t.startswith("shl rbp,0Ah") or t.startswith("shl rbp,10"): c["odd entries"] += v[0]
    if t.startswith("add eax,100h"): c["carries of a cursor"] += v[0]
    if t.startswith("lea rbx,[r13"): c["to the deep routine"] += v[0]
    if t.startswith("mov edx,") : c["lane leaves"] += v[0]
print(dict(c))
d = rng(S["cfe_deep"], S["cfe_deep64"]); print("deep routine entered", d[S["cfe_deep"]][0], "; to Rust", sum(v[0] for v in d.values() if v[4].startswith("push rcx")))
mis = collections.Counter()
for k, v in list(hot.items()) + list(cold.items()) + list(d.items()):
    if v[2]: mis[("main " if k in hot else "rare ") + v[4].split()[0]] += v[2]
print("mispredicts", dict(mis))
