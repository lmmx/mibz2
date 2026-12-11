"""Per-dyadic-level Smart LTR cost on the climbed tapes in seeded-deep.txt.

For pair interval [L, 2L), Q_k counts a-queries with pair index there (as in Seat B's 08:18
telescoping). Prints Q_k - 3L/4 next to the parent interval's Q_{k-1} - 3(L/2)/4, to see
whether an expensive level is paid for by a cheap parent, as Seat B's inequality
Q_k + Q_{k-1}/2 <= L + O(1) allows.
"""
import re
from collections import Counter
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
MODEL = run_path(str(PROBES / "exchange-seat-b/smart-ltr-periods/check.py"))

for line in (Path(__file__).parent / "seeded-deep.txt").read_text().splitlines():
    mt = re.match(r"\s+best raw tape: ([01]+)", line)
    if not mt:
        continue
    bits = [int(c) for c in mt.group(1)]
    m = len(bits)
    _, log = MODEL["read"](bits, trace=True)
    q = len(log)
    per = Counter()
    for _, r, _, _ in log:
        j = r if r < m else r - m
        per[max(j, 1).bit_length() - 1] += 1
    print(f"m={m}: Q={q}, Q-3m/4={q - 3*m/4:+.2f}")
    print("  level  [L,2L)        Q_k   Q_k-3L/4")
    for k in sorted(per):
        lo, hi = 2**k, min(2**(k + 1), m)
        print(f"  {k:5}  [{lo},{hi})  {per[k]:9}  {per[k] - 3*(hi-lo)/4:+8.2f}")
