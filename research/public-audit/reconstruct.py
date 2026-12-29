"""Cross the bitstream, historical probe, actual 0.5.39 route, and two math walks.

No assumption that runs at different points in this pipeline count the same thing.
Each step is checked on its own population. Pass the output from independent.cpp
as an optional argument to include the all-arrows sweep.
"""
import csv,sys
from collections import Counter,defaultdict
from pathlib import Path
A=Path(__file__).resolve().parent
I=A/'inventory'
D=A.parent/'cost-map/results'
def raw(p):
    return csv.DictReader(p.open(),delimiter='\t')
def rows(p):
    return [{k:int(v) if v.isdigit() else float(v) for k,v in row.items() if v and v!='-' and k!='id'} for row in raw(p)]
R=rows(I/'reconstructed.tsv')
C=rows(D/'block-costs.tsv')
L=rows(I/'live-census.tsv')
openb=[r for r in R if r['open_path']]
assert len(R)==len(C)==431 and len(openb)==len(L)==233
def counts(data,*fields):
    return [sum(r[k] for r in data) for k in fields]
for b,(r,c) in enumerate(zip(R,C,strict=True)):
    assert b==r['block']==c['block']
    assert all(r[k]==c[k] for k in ['n','out_bytes','huff_syms','rle1_runs'])
    assert r['zero_ranks']+r['huff_syms']-r['zero_digits']==r['n']
    assert r['n']+r['sum_k']-r['rle1_runs']==r['out_bytes']
    assert r['sum_k']==c['rle1_extra_bytes']
    assert r['run_path']*r['mtf_runs']==c['mtf_runs'],(b,r,c)
    assert r['open_path']==c['is_open'],(b,r,c)
    if not c['is_open']:continue
    assert r['m']==r['hops']==c['tour_len']==c['m'] and r['strips']==c['strips']
    assert r['period']==r['n']==c['spelled_len']
    assert r['m']<r['n']
for i,(r,x) in enumerate(zip(openb,L,strict=True)):
    assert x['seq']==i and x['cycles']==1 and x['marked_cycle']==r['hops']
    assert r['maximal_runs']==x['runs'] and r['mtf_runs']==x['records']
    assert x['m_kernel']==r['m']
    assert all(r[k]==x[k] for k in ['n','p','m','strips'])
print('Verified one-to-one 431 stream blocks, 233 Open identities, 233 full marked cycles.')
print('Routes (records, Open)',Counter((r['run_path'],r['open_path']) for r in R))
print('Potential cap-127 records on the 48 column routes',sum(r['mtf_runs'] for r in R if not r['run_path']))
print('Actual historical total records (one copy)',sum(r['mtf_runs'] for r in C))
print('Column compact symbols include EOB only in selection length, symbol 256 total',counts(R,'symbol_256'))
print('Census fields words, longest',counts(L,'words','longest'),'. Longest reconstructed word',max(r['longest_hop'] for r in openb))
print('m minimum, median, maximum',*[sorted(r['m'] for r in openb)[i] for i in [0,116,232]])
for name,obs in [('one copy',R),('Open',openb)]:
    print(name)
    for field in ('huff_syms wide packed_model zero_digits zero_ranks maximal_runs mtf_runs n m strips thick_p hops rle1_runs zero_k one_k sum_k out_bytes'.split()):
        print(' ',field,counts(obs,field)[0])
    print(' final change',sum(r['out_bytes']-r['n'] for r in obs))
    print(' selector thresholds',Counter(3 if r['selectors']>=1024 else 2 if r['selectors']>=64 else 1 for r in obs))
    print(' de facto n/m',sum(r['n'] for r in obs)/sum(r['m'] for r in obs))
print('Rows with at least one used code longer than 10 bits',sum(r['wide']>0 for r in R),
    'longest',max(r['longest'] for r in R))
print('No trace of speculative table execution is inferred from these counts.')
if len(sys.argv)==1:sys.exit()
def by(p):
    s=rows(p);q={(r['block'],r['limit']):r for r in s};assert len(q)==len(s)==3029
    return q
S=by(Path(sys.argv[1]))
P=by(D/'param-sweep-blocks.tsv')
assert S.keys()==P.keys()
diffs=Counter()
nobs=Counter()
bad=defaultdict(list)
def check(who,b,a,c,fields,eps=0):
    for f in fields.split():
        i,j=f.split('=') if '=' in f else (f,f)
        nobs[who]+=1
        if abs(a[i]-c[j])>eps:
            diffs[who,i]+=1
            if len(bad[who,i])<2:bad[who,i].append((b,a[i],c[j]))
for key,r in S.items():
    assert r['init_nodes']-r['final_nodes']==r['equal']+r['self_close']
    assert r['steps']==sum(r[v] for v in 'self_close equal bot_wins top_wins'.split())
    assert r['bands']<=3*r['strips']+R[key[0]]['alpha']-2
    assert r['area']==R[key[0]]['n']
    check('sweep',key,r,P[key],'m strips init_nodes steps bands '+' '.join(f'{k}_{x}' for k in ['bl','ls','lb'] for x in [4,8,12,16,24,32,48,64]))
for r,x in zip(openb,L):
    b=r['block']
    o=S[b,16]
    assert o['ls_16']-o['inner_checked_long']==C[b]['long_spells'],(b,o,C[b])
    check('costs',b,o,C[b],'m strips init_nodes final_nodes steps self_close bot_wins top_wins equal removed_med removed_p90 removed_max zorich_batches puts put_bytes bands bands_short bl_16=bands_long num_pages evac_codes area=spelled_len area=removed_sum')
    check('distance',b,o,x,'d_lt16 d_lt1024 d_lt8192 d_lt65536 d_sum d_p50 d_p90')
    check('log',b,o,x,'d_log2_sum',.00051)
    check('tour',b,o,r,'longest=longest_hop')
    assert abs(C[b]['removed_mean']-r['n']/o['steps'])<=.000051
print('All comparisons',nobs)
print('Review',diffs,dict(bad))
print('Arrows checked over all block and limit choices',counts(S.values(),'m')[0])
print('Ordinary row steps over all those choices',counts(S.values(),'area')[0])
obs=[r for r in S.values() if r['limit']==16]
print('Extremal segment lengths across 233 x 96 anchors',min(r['min_segment'] for r in obs),max(r['max_segment'] for r in obs))
for f in 'steps init_nodes final_nodes bot_wins top_wins equal self_close puts put_bytes zorich_batches bands bands_short bl_16 ls_16 lb_16 inner_checked_long num_pages evac_codes'.split():
    print(f,counts(obs,f)[0])
assert not diffs
with (I/'arrows.tsv').open('w') as f:
    for line in Path(sys.argv[1]).read_text().splitlines():print('\t'.join(x or '-' for x in line.split('\t')),file=f)
