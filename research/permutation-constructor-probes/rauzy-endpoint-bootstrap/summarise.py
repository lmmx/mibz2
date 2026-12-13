#!/usr/bin/env python3
"""Summarize the immutable paired screen without changing its decision rule."""
import csv
from pathlib import Path
import statistics

root = Path(__file__).resolve().parent / 'data'
output = ['family\tsweep\tblocks\tmedian_ratio\tmax_ratio\tcontrol_spread\tverdict']
for family in ['text','runs','pattern','random','records']:
    rows=list(csv.DictReader((root/f'{family}.tsv').open(),delimiter='\t'))
    expected = {(str(rep), block, arm) for rep in range(5) for block in {r['block'] for r in rows} for arm in ['scan0', 'bulk0', 'scan1', 'bulk1']}
    observed = {(r['round'], r['block'], r['arm']) for r in rows}
    assert observed == expected and len(rows) == len(expected) and all(r['exact'] == 'true' for r in rows), f'{family}: incomplete or inexact screen'
    for sweep in ['0','1']:
        reference=[]
        ratios=[]
        for rep in range(5):
            group=[r for r in rows if int(r['round'])==rep]
            totals={arm:sum(int(r['total_ns']) for r in group if r['arm']==arm+sweep) for arm in ['scan','bulk']}
            reference.append(totals['scan'])
            ratios.append(totals['bulk']/totals['scan'])
        spread=max(reference)/min(reference)
        median=statistics.median(ratios)
        verdict='INCONCLUSIVE' if spread>1.15 else ('PASS' if median<=.95 and max(ratios)<=1.05 else 'NO_GAIN')
        blocks=len({r['block'] for r in rows})
        output.append(f'{family}\t{sweep}\t{blocks}\t{median:.6f}\t{max(ratios):.6f}\t{spread:.6f}\t{verdict}')
print('\n'.join(output))
