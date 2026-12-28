import re, sys, os
for r in ("preader-2", "preader-4", "preader-10", "par-2", "par-4", "par-10"):
    p = f"w/routes-{r}.txt"
    if not os.path.exists(p) or not os.path.getsize(p): continue
    ls = open(p).read().splitlines(); print(ls[0])
    n = 0
    for l in ls[1:]:
        g = re.match(r"(\w+) (\d+) 31 candidate (\S+)% (\S+)%\s+shipped again (\S+)% (\S+)%", l); n += 1
        if g is None: print("??", l[:150])
        elif float(g[3]) > 5 and float(g[4]) > 5: print("   both:", l[:230])
        elif float(g[3]) > 12: print("   median:", l[:230])
    print("  ", n, "files of 31 runs")
