"""Sum a cachegrind.out file per function (fn=), across inlined source files (fl=). Prints JSON
{fn: {event: count}} for the functions named on the command line (or all). usage: cgsum.py FILE [fn ...]"""
import json, re, sys
from collections import defaultdict
path = sys.argv[1]
want = sys.argv[2:]
events = None
tot = defaultdict(lambda: None)
cur = None
with open(path) as f:
    for line in f:
        if line.startswith("events:"):
            events = line.split()[1:]
        elif line.startswith("fn="):
            cur = line[3:].strip()
        elif line[:1].isdigit() and cur is not None:
            v = [int(x) for x in line.split()[1:]]
            v += [0] * (len(events) - len(v))
            t = tot[cur]
            tot[cur] = v if t is None else [a + b for a, b in zip(t, v)]
out = {}
for fn, v in tot.items():
    short = fn.split("::")[-1] if "lcs_kernel" in fn else fn
    if want and short not in want and fn not in want:
        continue
    if not want and "lcs_kernel" not in fn and not fn.startswith("__mem") and not fn == "rd":
        continue
    d = dict(zip(events, v))
    if short in out:
        out[short] = {k: out[short][k] + d[k] for k in d}
    else:
        out[short] = d
print(json.dumps(out))
