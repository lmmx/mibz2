"""Find a small reachable equal-itinerary join in the journal binary family."""
import json
from pathlib import Path

from check import Check, oc

check = Check()
for k in range(1, 26):
    perm, labels = oc.bwt_input(oc.Lk(k))
    for policy in ('phase', 'stretch', 'c1', 'full'):
        check.trajectory(f'L_{k}', perm, labels, 'itin', policy, 9)
out = {'counts': dict(check.counts), 'witness': check.witness,
       'trajectories': check.rows}
Path(__file__).with_name('small_witness.json').write_text(json.dumps(out, indent=2) + '\n')
print(check.counts, None if check.witness is None else
      (check.witness['name'], len(check.witness['rows']), check.witness['bound'], check.witness['actual']))
