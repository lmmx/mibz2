import math
import statistics as st
import sys
from pathlib import Path


def report(samples, k):
    a, b = ([v[k] for v in samples[t]] for t in ["stock", "test"])
    x = [math.log(v / u) for u, v in zip(a, b, strict=True)]
    if not x:
        return "none"
    avg = st.mean(x)
    return f"{len(x):2} {st.median(a):6.2f} -> {st.median(b):6.2f} {math.exp(avg):.4f} ({math.exp(st.median(x)):.4f})"


for f in sys.argv[1:]:
    s = {"stock": [], "test": []}
    for line in Path(f).read_text().splitlines():
        i, a, c, w, *_ = line.split()
        if i != "0":
            s[a].append([int(c) * 1e-6, int(w) * 1e-6])
    print(Path(f).name, report(s, 0), report(s, 1))
