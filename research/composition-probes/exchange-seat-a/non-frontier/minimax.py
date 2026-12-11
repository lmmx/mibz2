"""Exact deterministic minimax full-disclosure cost over ALL endpoint-fixed paired tapes.

Uses Seat C's `exact_3start` (three-start-orientation/verify.py) unchanged: the minimum
depth of a legal adaptive decision tree (only the three bucket starts initially eligible,
offers from each paid record, any eligible rank may be queried) that identifies the tape
among the candidate set. Here the candidate set is every tape of m pairs with both end
orientations one, i.e. the universe the adversarial climbs search. Identification of the
tape is full disclosure. Compared with floor(3m/4) and with Smart LTR's worst case.
"""
import sys
import time
from itertools import product
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
SEATC = run_path(str(PROBES / "exchange-seat-c/three-start-orientation/verify.py"))
MODEL = run_path(str(PROBES / "exchange-seat-b/smart-ltr-periods/check.py"))

for m in [int(x) for x in sys.argv[1:]] or [6, 8, 10]:
    tables, offers = [], []
    smart = 0
    for c in product((0, 1), repeat=m - 2):
        bits = (1, *c, 1)
        _, recs, offs = SEATC["records_for_paired_bits"](list(bits))
        tables.append(recs); offers.append(offs)
        smart = max(smart, sum(MODEL["read"](bits)[0].values()))
    t = time.time()
    d = SEATC["exact_3start"](tables, offers, (0, m, 2 * m - 1))
    print(f"m={m:2} tapes={len(tables):5}  minimax={d:2}  floor(3m/4)={3*m//4:2}  Smart LTR worst={smart:2}  ({time.time()-t:.1f}s)", flush=True)
