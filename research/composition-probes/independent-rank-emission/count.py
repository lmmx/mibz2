"""Read the untimed safe observer, guarding against partial or mismatched evidence."""
from collections import Counter
from pathlib import Path
import sys

P = Path(__file__).resolve().parent
print("file jobs visits bands claims short redirected_codes evac_codes copy_bytes_removed tape_bytes_redirected pages")
for name in ("wiki", "x4", "h06"):
    f = (P/"evidence"/("E1-"+name+".counts")).read_text().splitlines()
    jobs = Counter()
    used = Counter()
    visits = claims = short = direct = evac = pages = bands = 0
    for line in f:
        kind, *fields = line.split()
        root, m, *x = map(int, fields)
        if kind == "edit":
            bits, end, queue, count = x
            assert root < m <= (1<<bits) and queue > 0
            visits += m
            bands += count
            jobs[(root,m)] += 1
        elif kind == "use":
            saved, np, n, end = x
            assert 0 <= saved <= m and np*1024 <= n <= end
            used[(root,m)] += 1
            pages += np
            claims += 1
            direct += m
            evac += saved
        else:
            assert kind == "short"
            short += 1
            used[(root,m)] += 1
    assert used <= jobs
    print(name, sum(jobs.values()), visits, bands, claims, short, direct, evac, 4*evac, 2*direct, pages)
