"""Whole-corpus twin / strand counts from census-tour (all 233 blocks); writes all233_strands.txt."""
import json
rows = [json.loads(l) for l in open('/home/user/mibz2/research/inversion-discovery/map/census-tour/out/all233.jsonl')]
m = sum(r['m'] for r in rows); tw = sum(r['m'] - r['pieces_P1'] for r in rows)
st = sum(r['cotravel']['1']['runs'] for r in rows); steps = sum(round(r['cotravel']['1']['step_frac'] * r['m']) for r in rows)
ge8 = sum(r['cotravel']['1']['visits_in_runs_ge8'] for r in rows)
print('233 blocks: m', m, 'twins', tw, tw / m, 'strands(cotravel d=1 runs)', st, st / m, 'cotravel steps', steps,
      'mean', tw / st, 'steps in runs>=8', ge8, ge8 / tw)
