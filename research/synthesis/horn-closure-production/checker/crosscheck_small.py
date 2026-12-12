"""Cross-check horn_closure_census.cpp --columns against the journal's Python references.

Every single-cycle column of horn_zero_payment_check.py (binary <= 12, ternary <= 8, quaternary <= 7): Horn verdict, synchronous
least-fixed-point rounds, pair count, and the T10 wake rule's free-move count and residual.

    python3 crosscheck_small.py PATH/TO/horn_closure_census_binary
"""

import csv, io, os, subprocess, sys

J = os.path.join(
    os.path.dirname(os.path.abspath(__file__)),
    "../../../../docs/journal/2026-12-08-routing-and-spelling",
)
sys.path.insert(0, os.path.abspath(J))
from rauzy_pieces import single_cycle_columns
from horn_zero_payment_check import static_marks
from wake_rule_check import closure_events

cols, ref = [], []
for col, b in single_cycle_columns(((2, 12), (3, 8), (4, 7))):
    n = len(col)
    ok, left, rounds, npairs = static_marks(dict(b), n)
    e = dict(b)
    steps, _ = closure_events(e)
    rows = {r for x in e.values() for r in range(x.top, x.top + x.width)} if len(e) > 1 else set()
    cols.append("".join(chr(97 + c) for c in col))
    ref.append((ok, rounds, npairs, steps, len(rows)))
out = subprocess.run(
    [sys.argv[1], "--columns"],
    input="\n".join(cols) + "\n",
    capture_output=True,
    text=True,
    check=True,
)
got = list(csv.DictReader(io.StringIO(out.stdout)))
assert len(got) == len(ref)
bad = 0
for g, (ok, rounds, npairs, steps, nrows) in zip(got, ref):
    mine = (
        g["zero_payment"] == "1",
        int(g["lfp_rounds"]),
        int(g["pairs"]),
        int(g["wake_steps"]),
        int(g["wake_rows_left"]),
    )
    if (
        mine != (ok, rounds, npairs, steps, nrows)
        or g["verdict_agree"] != "1"
        or g["residual_agree"] != "1"
    ):
        bad += 1
        if bad < 5:
            print("mismatch", g["window"], mine, (ok, rounds, npairs, steps, nrows))
print(f"{len(ref)} columns; mismatches {bad}; zero-payment {sum(r[0] for r in ref)}")
sys.exit(bad != 0)
