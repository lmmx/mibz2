import csv
from collections import defaultdict
groups = defaultdict(list)
with open('names.tsv') as f:
    for r in csv.DictReader(f, delimiter='\t'):
        row = {k:int(v) for k,v in r.items()}
        assert row['m']==row['cycle']
        groups[row['h'],row['K']].append(row)
print('h K n m thin-runs letters H extra% internal-tails bands pieces large-rows% long-frag widened wide maxbits maxH')
for (h,k),rows in groups.items():
    assert len(rows)==431
    def s(field):
        return sum(r[field] for r in rows)
    print(h,k,s('n'),s('m'),s('runs'),s('letters'),s('space'),
          f"{100*(s('space')/s('m')-1):.2f}",s('tails'),s('bands'),
          s('fragments'),f"{100*s('large')/s('m'):.2f}",s('long'),
          sum(r['bits']>r['old'] for r in rows),s('wide'),
          max(r['bits'] for r in rows),max(r['space'] for r in rows))
