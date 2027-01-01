"""Median paired ratios. Percentile intervals resample complete pairs, 10k draws."""
import collections, random, sys, json
from statistics import median
from pathlib import Path

rows = collections.defaultdict(dict)
rng = random.Random(542)
arm = sys.argv[1]
data = [json.loads(line) for line in Path(arm+'.jsonl').read_text().splitlines()]
for row in data:
    key = (row['file'],row['api'],row['layout'])
    pair = rows[key].setdefault(row['pair'],{})
    assert row['arm'] not in pair
    pair[row['arm']] = row
print('file api layout pairs base_ms new_ms ratio lo hi wins base_KiB new_KiB RSS_ratio'.replace(' ','\t'))
for key, pairs in sorted(rows.items()):
    if any(len(p)!=2 for p in pairs.values()): continue
    def values(a):
        return [p[a]['calls'][1]['ms'] for p in pairs.values()]
    def rss(a):
        return [p[a]['rss_kib'] for p in pairs.values()]
    b,c=values('base'),values(arm)
    ratios=[y/x for x,y in zip(b,c,strict=True)]
    n=len(ratios)
    boot=sorted(median(rng.choices(ratios,k=n)) for _ in range(10000))
    rb,rc=median(rss('base')),median(rss(arm))
    print(*key,n,round(median(b),3),round(median(c),3),round(median(ratios),5),
          round(boot[249],5),round(boot[9749],5),sum(r<1 for r in ratios),rb,rc,
          round(rc/rb,5),sep='\t')
