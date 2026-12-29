"""Run from repo root with the evidence snapshot available locally."""
from statistics import median, geometric_mean
import csv, json, re, io, tarfile, hashlib, subprocess
from collections import defaultdict
from pathlib import Path
E='e9c79a00e281b4e285669cf3a2bdac055ed39603'
def read(name):
    def get(path): return subprocess.check_output(['git','show',E+':'+path])
    b=get(name+'.tar.gz')
    h=hashlib.sha256(b).hexdigest()
    assert h==get(name+'.tar.gz.sha256').decode().split()[0]
    tar=tarfile.open(fileobj=io.BytesIO(b))
    rows=list(map(json.loads,tar.extractfile(name.split('/')[-1]+'/runs.jsonl')))
    print(name,h,len(rows))
    return rows
r=read('release-0534-apis/run-20261220T205027Z')
guide=Path('docs/site/getting-started/which-api.md').read_text()
arms=['mibz2-whole','mibz2-inmem','mibz2-inmem-lent','mibz2','mibz2-mem-lent','mibz2-file','mibz2-file-inmem','mibz2-file-whole']
for a,line in zip(arms,[x for x in guide.splitlines() if x.startswith('|') and '→' in x],strict=True):
    nums=[]
    for c in ['wikidata','wikidata-x4','text']:
        for base in (True,False):
            samples=[x for x in r if x['corpus']==c and x['arm'].split('@')[0]==a and ('@' in x['arm'])==base]
            assert len(samples)==12 and all(x['threads']==10 for x in samples)
            nums.append('%.2f'%(samples[0]['out']/1e9/median(x['wall'] for x in samples)))
    printed=re.findall(r'\d+\.\d+',line)
    print(a,*nums,'match' if nums==printed else ('printed '+str(printed)))
print('rows in order: Wikidata x1, x4, text. Each pair base then candidate, GB/s by median process wall')
for name in ['run-20261227T220253Z','decode-parallel-20261227T221429Z','decode-parallel-20261227T224630Z','in-memory-20261227T222128Z']:
    r=read('release-scaling/'+name)
    groups=defaultdict(dict)
    for x in r:
        groups[x['corpus'],x['threads'],x['arm']][x['round']]=x
    print('corpus threads arm rounds median GB/s process and (if available) api / geomean paired time ratios to first arm')
    for c,t in sorted({k[:2] for k in groups}):
        arms=[a for cc,tt,a in groups if (cc,tt)==(c,t)]
        ref=groups[c,t,arms[0]]
        for a in arms:
            d=groups[c,t,a]
            s=next(iter(d.values()))
            assert all(d[i]['out']==ref[i]['out'] and d[i]['hash']==ref[i]['hash'] for i in d)
            print(c,t,a.split('@')[0]+('@base' if '@' in a else ''),len(d),*[f"{s['out']/1e9/median(v[k] for v in d.values()):.3f}/{geometric_mean(d[i][k]/ref[i][k] for i in d):.5f}" for k in ('wall','api_s') if s.get(k)])
data=[{k:float(v) for k,v in x.items()} for x in csv.DictReader(open('research/cost-map/results/block-costs.tsv'),delimiter='\t') if x['is_open']=='1']
for x in data:
    assert x['steps']==sum(x[k] for k in ('self_close','bot_wins','top_wins','equal'))
    assert x['init_nodes']-x['final_nodes']==x['equal']+x['self_close']
    assert x['removed_sum']==x['spelled_len']==x['n']
    assert x['tour_len']==x['m']
    assert x['out_bytes']==x['n']+x['rle1_extra_bytes']-x['rle1_runs']
print('Open rows checked',len(data),'17/18-bit',sum(65536<x['m']<=262144 for x in data))
