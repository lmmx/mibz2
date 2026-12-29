"""Reprice the historical planner. Keep the assumptions visible.

Recompute medians from individual JSON observations, independently of the
counter readback and planner. A match here audits the arithmetic of the
model, not the attainability of any projected cycle count.
"""
from pathlib import Path
import csv,json,io,hashlib,subprocess,tarfile,math,statistics as stat
from collections import Counter,defaultdict
A=Path(__file__).resolve().parent
R=A.parent
I=A/'inventory'
D=R/'cost-map/results'
def data(p):
    return list(csv.DictReader((s for s in p.open() if not s.startswith('#')),delimiter='\t'))
def doc(name):
    return json.loads((D/(name+'.json')).read_text())
def same(x,y):
    assert math.isclose(float(x),float(y),rel_tol=1e-8,abs_tol=1e-8),(x,y)
f=doc('i9-floors')
p=doc('i9-prices')
B=f['baseline_x4']
C=data(D/'block-costs.tsv')
O=[r for r in C if int(r['is_open'])]
for k,x in p['counts_x1'].items():
    n=len(C if k=='blocks_all' else O) if k.startswith('blocks') else sum(int(r[k.removesuffix('_all')]) for r in (C if k.endswith('_all') else O))
    same(n,x)
    same(n*4,p['counts_x4'][k])
out=4*sum(int(r['out_bytes']) for r in C)
same(B['out_bytes'],out)
source=doc('i9-stage-counters')['source']
asset,=[r for r in data(I/'bundles.tsv') if r['bundle']==source['bundle']]
raw=subprocess.check_output(['git','cat-file','blob',asset['git_object']])
assert hashlib.sha256(raw).hexdigest()==source['bundle_sha256']==asset['sha256']
med=stat.median
price=p['stage_counters_i9']['default']
ms={}
wall={}
with tarfile.open(fileobj=io.BytesIO(raw)) as archive:
    for run,c in price.items():
        trials=[]
        for passname in ('core','td_l1a','td_l1b'):
            member,=[n for n in archive.getnames() if n.endswith('/stage_counters/default-'+run+'-'+passname+'.jsonl')]
            log=list(map(json.loads,archive.extractfile(member)))
            assert len(log)==7
            if passname=='core':
                print(run,'core wall ms (7)',med(x['wall_s'] for x in log)*1000)
            trials.extend(log[1:] if run=='10t_stream' else log)
        wall[run]=med(x['wall_s'] for x in trials)*1000
        same(c['wall_ms_x4']['median'],wall[run])
        print(run,'planner wall ms',len(trials),'samples',wall[run],out/1e6/wall[run],'GB/s')
        ms[run]={}
        for k,v in c['stages'].items():
            all_roles=[[r['stages'][k] for r in t['perf']['roles'].values()] for t in trials]
            ms[run][k]=med(sum(s['ns'] for s in roles) for roles in all_roles)/1e6
            same(ms[run][k],v['ms_x4']['median'])
            same(v['ns_per_unit']['median'],ms[run][k]*1e6/v['count_x4'])
        if run=='10t_stream':
            overhead=med(sum(r['stages']['other_overhead']['pmus']['cpu']['v'][0] for r in t['perf']['roles'].values()) for t in trials[:6])
            scanner=ms[run]['huffman_scan']+med(t['perf']['roles']['scanner']['stages']['other_overhead']['ns'] for t in trials)/1e6
s,t,u=[ms[k] for k in ('1t','10t_stream','10t_direct')]
curve={int(r['k']):{k:float(v) for k,v in r.items()} for r in data(R/'distillate/results/i9-l3-curve.tsv')}
fee=overhead/curve[10]['clock_GHz']/1e6
active=sum(t[k] for k in 'huffman_scan mtf_rle2 pass1 induction wiring chase_or_walk spell_settle rle1 crc fallback_bwt'.split())+fee
parallel=active+u['magic_scan']+u['huffman_scan']-t['huffman_scan']
target=out/1e7
for k,y in {'10t_stream_scanner_ms':scanner,'10t_stream_active_cpu_ms':active,
        '10t_parallel_fused_base_cpu_ms':parallel,'10t_parallel_fused_base_wall_ideal_ms':parallel/10,
        '10t_parallel_fused_base_gb_s_ideal':out/1e5/parallel,'10gbs_target_wall_ms':target,
        '10gbs_realistic_cpu_budget_ms':target*9.5,'cpu_cut_needed_realistic_ms':parallel-target*9.5}.items():
    same(B[k],y)
    print(k,y)
print('Scanner reciprocal in units of decoded GB/s',out/1e6/scanner)
a=list(map(json.loads,(R/'explorations/v6-in-context/vm/stage-wall-base-v6-v6b.jsonl').open()))
vm=[x['perf']['roles']['main']['stages'] for x in a if x['arm']=='base']
assert len(vm)==6
fracs={k:med(v['induction' if k=='elim_seal' else k]['ns'] for v in vm) for k in ['elim_construct','elimination','elim_seal']}
fracs={k:v/sum(fracs.values()) for k,v in fracs.items()}
print('VM allocation of combined i9 induction stage',fracs)
fp=[r for r in data(R/'distillate/results/footprint-233.tsv') if r['stage']=='chase']
assert len(fp)==233
def latency(a):
    c=curve[a]
    total=0
    for r in fp:
        p1,p2=(float(r['miss@'+size+'KiB']) for size in ('32','256'))
        total+=float(r['loads'])*((1-p1)*4/c['clock_GHz']+(p1-p2)*c['ns_128KiB']+p2*(c['ns_1MiB']+c['ns_2MiB'])/2)
    return total/sum(int(r['m']) for r in O)
unit=dict(huff_sym='huff_syms_all',mtf_run='mtf_runs_all',strip='strips',step='steps',band='bands',row='m')
with (I/'headroom.tsv').open('w') as f1:
    w=csv.writer(f1,delimiter='\t',lineterminator='\n').writerow
    w('threads stage count unit source current_ns assumed_ns reference_ms scenario_ms conditional_delta_ms percent_of_reference_total'.split())
    for a,h,den in ((1,s,wall['1t']),(10,t,active)):
        suffix='1t' if a==1 else '10t_cpu'
        floor=s['other_overhead']+s['fallback_bwt'] if a==1 else fee+t['fallback_bwt']+u['magic_scan']
        head=0
        for row in f['headroom']:
            k=row['stage']
            n=p['counts_x4'][unit[row['unit']]]
            same(n,row['count_x4'])
            if k in fracs:
                ms0=h['induction']*fracs[k]
                src='i9 total times a VM fraction'
            elif k=='spell_settle_bundle':
                ms0=h['spelling' if a==1 else 'spell_settle']+h['rle1']+h['crc']
                src='sum of stage medians'
            else:
                ms0=h[k]
                src='stage median'
            ghz=curve[a]['clock_GHz']
            ns1=max(2.71/ghz,latency(a)/6) if k=='chase_or_walk' else row['plausible_floor_cyc']/ghz
            ns0=ms0*1e6/n
            ms1=n*ns1/1e6
            delta=max(0,ms0-ms1)
            floor+=ms1
            head+=delta
            for key,y in {f'cur_{suffix}_ms':ms0,f'floor_{suffix}_ms':ms1,f'headroom_{suffix}_ms':delta,
                   f'headroom_{suffix}_share':delta/den,f'floor_{a}t_ns':ns1,f'price_{a}t_ns':ns0}.items():
                same(row[key],y)
            w([a,k,n,row['unit'],src,ns0,ns1,ms0,ms1,delta,100*delta/den])
        for key,y in {'1t_floor_ms' if a==1 else '10t_floor_cpu_ms_with_magic':floor,
                      '1t_headroom_ms' if a==1 else '10t_headroom_cpu_ms':head}.items():
            same(f['totals'][key],y)
        print(a,'conditional saving ms',head,'scenario ms',floor,'GB/s at perfect division',out/1e6*a/floor)
print('10T savings fraction required under stated 5% margin', (parallel-target*9.5)/head)
G=data(D/'param-sweep-grid.tsv')
P=data(D/'param-sweep-blocks.tsv')
assert len(G)==104 and len(P)==3029
for r in G:
    limit,inline=r['limit'],r['inline']
    block=[b for b in P if b['limit']==limit]
    assert len(block)==233
    for k in 'm strips steps bands bands_long long_spells wide_edges_blks'.split():
        field={'bands_long':'bl_'+inline,'long_spells':'ls_'+inline,'wide_edges_blks':'wide_edges'}.get(k,k)
        same(r[k],sum(int(b[field]) for b in block))
    for k,v,d in [('mean_dict','dict_entries',1),('mean_spell_kib','sb_'+inline,1/1024),('mean_inl_kib','dict_entries',(int(inline)+1)/1024)]:
        assert abs(float(r[k])-stat.mean(int(b[v]) for b in block)*d)<=(.0500001 if k=='mean_dict' else .0050001)
summary=doc('param-sweep-summary')
for name,col in [('baseline_L16_I16',''),('best_L_at_I16_1tf_adj','t_1tf_adj_ms'),('best_L_at_I16_10pf_adj','t_10pf_adj_ms'),
                 ('best_L_at_I16_hist_bidi','hist_bidi_ce_ratio'),('best_I_at_L16_1tf_adj','t_1tf_adj_ms'),
                 ('best_2d_1tf_adj','t_1tf_adj_ms'),('best_2d_10pf_adj','t_10pf_adj_ms')]:
    cand=[r for r in G if ('_I16' not in name or r['inline']=='16') and ('_L16' not in name or r['limit']=='16')]
    r=min(cand,key=lambda b:float(b[col])) if col else cand[0]
    for k,v in summary[name].items():same(r[k],v)
    print(name,r['limit'],r['inline'],r.get(col,'-'),r['t_10pf_adj_ms'])
def err(x):
    if x['pred_wall_ratio'] is None or x['actual_wall_ratio'] is None:return None
    return round(100*(x['actual_wall_ratio']-x['pred_wall_ratio']),4)
with (I/'retrospective.tsv').open('w') as fh:
    fields='id mode pred_stage_ratio actual_stage_ratio pred_wall_ratio actual_wall_ratio'.split()
    w=csv.writer(fh,delimiter='\t',lineterminator='\n').writerow
    w([*fields,'actual_minus_predicted_wall_pp','reported_verdict'])
    rows=doc('retrospective-validation')
    for x in rows:
        w([*(x[k] for k in fields),err(x),x['verdict']])
print('Historical records',len(rows),'including',sum(err(x) is not None for x in rows),'wall ratio pairs.')
print('Not a blind holdout. Kernel, stage and wall changes are different comparisons.')
