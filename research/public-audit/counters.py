import tarfile, json, hashlib, subprocess, csv, io, statistics
from pathlib import Path
import numpy as np
p=Path('research/cost-map/results')
data=json.loads((p/'i9-stage-counters.json').read_text())
src=data['source']
blob=subprocess.check_output(['git','show','e9c79a00e281b4e285669cf3a2bdac055ed39603:'+src['bundle']])
assert hashlib.sha256(blob).hexdigest()==src['bundle_sha256']
print(src)
t=tarfile.open(fileobj=io.BytesIO(blob))
median=statistics.median
for build,modes in data['builds'].items():
 for mode,ref in modes.items():
    path=next(s for s in t.getnames() if s.endswith(f'/stage_counters/{build}-{mode}-core.jsonl'))
    rows=list(map(json.loads,t.extractfile(path)))
    assert len(rows)==7 and all(x['out_bytes']==src['out_bytes'] for x in rows)
    assert {x['sha256'] for x in rows if x['sha256']}=={'02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf'}
    wall=median(x['wall_s'] for x in rows)
    print(build,mode,wall,src['out_bytes']/wall/1e9)
    assert round(wall*1000,2)==ref['overall']['wall_ms_med']
    for role,summary in ref['roles'].items():
        tot=0
        for name,d in summary['stages'].items():
            vals=[np.sum([v['stages'][name]['pmus']['cpu']['v'] for r,v in x['perf']['roles'].items() if name in v['stages'] and (role=='all' or role.rstrip('s')==r)],axis=0) for x in rows]
            cyc,ins,br,miss=np.median(vals,axis=0)
            assert (cyc,ins)==(d['cycles_med'],d['insns_med']),(role,name,cyc,ins,d)
            tot+=cyc
            if role=='all':print(name,int(cyc),int(ins),'IPC %.3f br_miss_pct %.3f'%(ins/cyc,100*miss/max(1,br)))
        assert abs(tot-summary['total_cycles'])<10
def load(name):
    return {r['block']:r for r in csv.DictReader((p/name).open(),delimiter='\t') if r['is_open']=='1'}
counts=load('block-costs.tsv')
timings=load('stage-times-vm.tsv')
assert counts.keys()==timings.keys()
for stage,predictors in [('huffman_scan','huff_syms'),('mtf_rle2','mtf_runs'),('pass1','mtf_runs strips'),('pass1','mtf_runs m strips'),('elimination','steps'),('elimination','bot_wins top_wins equal'),('induction','steps'),('wiring','m bands'),('chase_or_walk','m'),('spelling','m long_spells')]:
    X=np.array([[1]+[float(r[k]) for k in predictors.split()] for r in counts.values()])
    y=np.array([float(timings[k][stage+'_med_us']) for k in counts])
    b=np.linalg.lstsq(X,y,rcond=None)[0]
    print(stage,predictors,'R2 %.5f intercept_us %.3f slope_ns'%(1-np.sum((y-X@b)**2)/np.sum((y-y.mean())**2),b[0]),np.round(b[1:]*1e3,4))
