"""Check each pair head-to-head, independently of the release report and displayed rates.

Argument is the normalised directory from archive.py. B465 specifically
uses one external executable for the previous release. A measurement of
peak RSS is already a maximum within a process. Report the median of those
process peaks and, separately, the largest peak.
"""
import json,sys,csv
from pathlib import Path
from collections import defaultdict
from statistics import geometric_mean,median
A=Path(__file__).resolve().parent
row,=[r for r in csv.DictReader((A/'inventory/bundles.tsv').open(),delimiter='\t') if r['bundle']=='release-0534-apis/run-20261220T205027Z.tar.gz']
g=defaultdict(lambda:defaultdict(dict))
print(row['bundle'],row['sha256'],row['rows'])
for x in map(json.loads,(Path(sys.argv[1])/(row['id']+'-1.jsonl')).open()):
    a,_,suffix=x['arm'].partition('@')
    assert x['threads']==10 and x['termination']=='success'
    p=g[a,x['corpus']][suffix]
    assert x['round'] not in p
    p[x['round']]=x
assert len(g)==64
with (A/'inventory/api-pairs.tsv').open('w') as out:
    w=csv.writer(out,delimiter='\t',lineterminator='\n').writerow
    w('arm corpus n bytes old_gbps new_gbps paired_wall paired_cpu median_peak_diff_mib max_peak_diff_mib'.split())
    for (arm,c),rows in sorted(g.items()):
        b,a=rows['base'],rows['']
        assert len(b)==12 and b.keys()==a.keys()
        assert len({(x['out'],x['hash']) for x in [*b.values(),*a.values()]})==1
        delta=lambda fn:(fn(t['rss_kb'] for t in a.values())-fn(t['rss_kb'] for t in b.values()))/1024
        ratio=lambda k:geometric_mean(a[i][k]/b[i][k] for i in a)
        size=next(iter(a.values()))['out']
        rates=[size/1e9/median(t['wall'] for t in armrows.values()) for armrows in (b,a)]
        w([arm,c,len(a),size,*rates,ratio('wall'),ratio('cpu'),delta(median),delta(max)])
        if (arm,c) in [('mibz2-file-inmem','pattern'),('mibz2-inmem-lent','text')]:
            print(arm,c)
            for key in ['wall','rss_kb']:
                print(key,'geomean ratio',ratio(key))
                for fn in (min,median,max):
                    y,z=[fn(v[key] for v in s.values()) for s in (b,a)]
                    print(fn.__name__,y,z,'delta MiB' if key=='rss_kb' else 'delta seconds',(z-y)/(1024 if key=='rss_kb' else 1))
print('64 matched comparisons, 12 successful pairs each, identical output size and hash in every group.')
