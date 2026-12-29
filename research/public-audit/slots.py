"""Re-score all tracked role/stage rows directly from the independent counter passes."""
from pathlib import Path
import csv,hashlib,io,json,subprocess,tarfile
from collections import Counter,defaultdict
from statistics import median
A=Path(__file__).resolve().parent
I=A/'inventory'
doc=json.loads((A.parent/'cost-map/results/i9-stage-counters.json').read_text())
source=doc['source']
bundle,=[r for r in csv.DictReader((I/'bundles.tsv').open(),delimiter='\t') if r['bundle']==source['bundle']]
raw=subprocess.check_output(['git','cat-file','blob',bundle['git_object']])
assert hashlib.sha256(raw).hexdigest()==source['bundle_sha256']
files={}
with tarfile.open(fileobj=io.BytesIO(raw)) as t:
    for obj in t:
        if '/stage_counters/' in obj.name and obj.name.endswith(('-core.jsonl','-td_l1a.jsonl','-td_l1b.jsonl')):
            files[obj.name.split('/')[-1]]=list(map(json.loads,t.extractfile(obj)))
def series(build,mode,role,stage,passname):
    logs=files[build+'-'+mode+'-'+passname+'.jsonl']
    assert len(logs)==source['reps']
    per=defaultdict(list)
    for row in logs:
        assert row['out_bytes']==source['out_bytes']
        evs=row['perf']['pmus'][0]['events']
        total=Counter()
        for worker,fields in row['perf']['roles'].items():
            if role!='all' and worker!=role.removesuffix('s'):continue
            v=fields['stages'][stage]
            total['ms']+=v['ns']/1.e6
            c=v['pmus']['cpu']
            for count,event in zip(c['v'],evs,strict=True):
                total[event['label']]+=count*event['scale']
        for k,val in total.items():per[k].append(val)
    return {k:median(v) for k,v in per.items()}|{'min_ms':min(per['ms'])}
mismatch=Counter()
sample={}
rows=0
with (I/'slots.tsv').open('w') as f:
    w=csv.writer(f,delimiter='\t',lineterminator='\n').writerow
    cols='cycles_med insns_med cycle_share_pct ipc insns_per_byte cycles_per_byte br_misses_med br_misses_per_kb br_miss_rate_pct wall_ms_min wall_ms_med retiring_pct bad_spec_pct fe_bound_pct be_bound_pct'.split()
    w(['build','mode','role','stage',*cols,'review'])
    for b,modes in doc['builds'].items():
        for mode,run in modes.items():
            for role,summary in run['roles'].items():
                core={s:series(b,mode,role,s,'core') for s in summary['stages']}
                tc=sum(x['cycles'] for x in core.values())
                assert abs(tc-summary['total_cycles'])<=10
                for name,claimed in summary['stages'].items():
                    rows+=1
                    x=core[name]
                    a,b2=[series(b,mode,role,name,s) for s in ['td_l1a','td_l1b']]
                    sa,sb=a['topdown_total_slots'],b2['topdown_total_slots']
                    if sa and sb:
                        r=a['topdown_slots_retired']/(2*sa)
                        fe=a['topdown_fetch_bubbles']/(2*sa)
                        bs=b2['topdown_slots_issued']/(2*sb)-r+b2['topdown_recovery_bubbles']/sb
                        be=1-r-bs-fe
                        pct=[100*r,100*bs,100*fe,100*be]
                    else:pct=[None]*4
                    ins=x['instructions'];cy=x['cycles'];miss=x['branch_misses'];n=source['out_bytes']
                    numbers=[cy,ins,100*cy/tc,ins/cy if cy else None,ins/n,cy/n,miss,miss*1000/n,
                             100*miss/x['branches'] if x['branches'] else None,x['min_ms'],x['ms'],*pct]
                    errors=[]
                    for k,v in zip(cols,numbers,strict=True):
                        got=claimed.get(k)
                        if v==got:continue
                        if None not in (v,got) and abs(v-got)<=0.00051:continue
                        errors.append(k)
                        mismatch[k]+=1
                        sample.setdefault(k,(b,mode,role,name,v,got))
                    w([b,mode,role,name,*numbers,' '.join(errors)])
print('Raw',bundle['bundle'],bundle['sha256'])
print(rows,'stage-role comparisons, 15 fields each. Absolute tolerance 0.00051 in printed units.')
print('Review',dict(mismatch))
for x in sample.items():print(x)
print('L1 refers here to the first level of Top-Down analysis. Retiring and front-end fractions use pass A, issue and recovery pass B, SMT correction per readback/rescore_smt.py lines 30-42.')
print('A sum of per-thread elapsed times does not measure end-to-end latency. Percent denominators are sums of stage cycle medians by role.')

