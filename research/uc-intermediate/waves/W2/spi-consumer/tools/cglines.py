"""Line-level Cachegrind attribution for one function family: prints, per source line, Ir, D1mr, DLmr, D1mw, DLmw,
Bcm. usage: python3 tools/cglines.py OUTFILE FN_SUBSTRING [FN_SUBSTRING...]"""
import collections
import sys

path, subs = sys.argv[1], sys.argv[2:]
ev = None
fl = fn = None
acc = collections.defaultdict(lambda: collections.Counter())
for line in open(path):
    if line.startswith("events:"):
        ev = line.split()[1:]
    elif line.startswith("fl="):
        fl = line[3:].strip().rsplit("/", 1)[-1]
    elif line.startswith("fn="):
        fn = line[3:].strip()
    elif line[:1].isdigit() and fn and any(s in fn for s in subs):
        p = line.split()
        c = acc[(fl, int(p[0]))]
        for e, v in zip(ev, p[1:]):
            c[e] += int(v)
tot = collections.Counter()
for c in acc.values():
    tot.update(c)
keys = ["Ir", "D1mr", "DLmr", "D1mw", "DLmw", "Bcm"]
print("file:line".ljust(28) + "".join(k.rjust(11) for k in keys))
for (f, ln), c in sorted(acc.items(), key=lambda kv: -(kv[1]["D1mr"] * 20 + kv[1]["Ir"])):
    if c["D1mr"] + c["D1mw"] + c["Bcm"] > 0.01 * (tot["D1mr"] + tot["D1mw"] + tot["Bcm"]) or c["Ir"] > 0.03 * tot["Ir"]:
        print(f"{f}:{ln}".ljust(28) + "".join(str(c[k]).rjust(11) for k in keys))
print("TOTAL".ljust(28) + "".join(str(tot[k]).rjust(11) for k in keys))
