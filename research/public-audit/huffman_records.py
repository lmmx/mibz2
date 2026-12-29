"""Read the saved experimental *summaries*. No timing samples inferred.

These are historical commits, some only on the original experiment branches.
The review sheet names the PRs. Read from local git objects with no checkout.
"""
import csv,re,subprocess
from pathlib import Path
A=Path(__file__).resolve().parent
R=A.parents[1]
I=A/'inventory'
def git(*args):return subprocess.check_output(['git',*args],cwd=R).decode().strip()
paths="""2c2f5bb8 explorations/hot-loop-chain-huffman path-shares-wikidata screen-default screen-jcc32 screen-default-v7-v9 screen-jcc32-v7-v9 mca-A-noaliastrue
bc989e75 composition-probes/huff-run-end-rewind verdict-default verdict-jcc32
b6f52ec1 composition-probes/symbol-counted-jumps screen1 screen2
f3237c27 explorations/selector-boundary-price default-final jcc32-final
655fc57c composition-probes/huff-stride-table heldout census
a4b23844 composition-probes/fixed-trip-group-lookups verdict-default verdict-jcc32 fixed-group-fits
eac2d829 composition-probes/selector-shuffle-front library-v2-default library-v2-jcc32
8eb06bf1 composition-probes/huff-boundary-quotient-automaton ceiling-default census-wikidata fit
4015cc52 composition-probes/heavy-tail-huff-tables heldout-default heldout-jcc port-default port-jcc"""
table={}
with (I/'huffman-records.tsv').open('w') as f:
    w=csv.writer(f,delimiter='\t',lineterminator='\n')
    w.writerow(['experiment','file','source','object'])
    for row in paths.splitlines():
        id,path,*names=row.split()
        rev=git('rev-parse',id+'^{commit}')
        for name in names:
            filename=f'research/{path}/results/{name}.txt'
            raw=git('show',rev+':'+filename)
            w.writerow([path.split('/')[-1],name,'https://github.com/lmmx/mibz2/blob/'+rev+'/'+filename,git('rev-parse',rev+':'+filename)])
            table[id,name]=raw.splitlines()
def arm(id,name,label,col=2):
    return float(next(l.split()[col] for l in table[id,name] if l.split()[:1]==[label]))
a=table['2c2f5bb8','path-shares-wikidata']
sites=[(int(l.split()[3]),l.endswith('hot')) for l in a if l.strip().startswith('lookup site')]
hot=sum(n for n,h in sites if h)
total=int(a[1].split()[-1])
print('Callgrind printed addresses total',sum(n for n,h in sites),'unitemised',total-sum(n for n,h in sites))
assert (hot,total)==(11200925,12013766)
print('Historical Callgrind hot sites, all sites, fraction, symbols/lookup',hot,total,hot/total,24978868/total)
prog=list(map(int,re.findall(r'\d{6,}',next(l for l in a if 'kernel Ir' in l))))
print('Simulated instruction fraction',prog[1]/prog[0])
print('Wikidata only, default and JCC-32B. First matching arm in each file.')
for end,arms in [('',range(1,7)),('-v7-v9',range(7,10))]:
    vals=[arm('2c2f5bb8','screen-'+build+end,'V'+str(i)) for i in arms for build in ('default','jcc32')]
    print('Variants',list(arms),min(vals),max(vals))
    assert (min(vals),max(vals))==((0.9859,1.0061) if not end else (1.0098,1.0753))
for build in ('default','jcc32'):
    print(build)
    g=lambda s,i:arm('f3237c27',build+'-final','A:'+s,i)
    print('Paired S/O, C/O',g('S',2),g('C',2))
    d=(g('O',6)-g('S',6))*1e6
    print('Sum of block minima in ms, O S C',*[g(s,6) for s in 'OSC'])
    print('ns per original run, per removed run',d/189117,d/(189117-1884))
    print('Same regrouped order C-S per original run',(g('C',6)-g('S',6))*1e6/189117)
    assert abs(d/189117-g('S',8))<.01
    print('Bridge, 431 blocks',arm('f3237c27',build+'-final','B:O'))
    print('Rewind, rewind with free count, fixed F60, 215 blocks',
          arm('bc989e75','verdict-'+build,'W4a'),arm('bc989e75','verdict-'+build,'W4o'),
          arm('a4b23844','verdict-'+build,'F60'))
    print(*table['eac2d829','library-v2-'+build][:2],sep='\n')
print('Default P, S1, B34',arm('b6f52ec1','screen2','P'),arm('655fc57c','heldout','S1'),arm('8eb06bf1','ceiling-default','B34'))
for build in ('default','jcc'):
    print('Port column',build)
    for l in table['4015cc52','port-'+build]:
        if l.startswith(('cc1.','libs.','text.','wikidata.')):print(l.split()[0],l.split()[6])
x=list(csv.DictReader((R/'research/composition-probes/carried-facts/results/counts.tsv').open(),delimiter='\t'))
assert len(x)==431
print('Split worker. Sums over per-block observations, including ordered adjacent table pairs distinct within each block.')
for k in 'selector_runs seams transitions same1 same10 fast multiple near_pairs'.split():
    print(k,sum(int(r[k]) for r in x))

priced=[r for r in x if int(r['m'])]
assert len(priced)==233
for k in 'selector_runs seams transitions same1 same10 fast multiple near_pairs'.split():
    print('priced subset',k,sum(int(r[k]) for r in priced))
assert sum(int(r['transitions']) for r in priced)==6688


# The historical performance archive has the Intel run, including the
# per-round stage observations. Don't treat the two repetitions as ten pairs.
import json,math,statistics
store='e5c41593db4e9140f7b1b89374533b3a288441d8'
merge='264ae5bb5bbf8bf3b722b78c31738e4754b660e1'
result=json.loads(git('show',store+':pr/'+merge+'.json'))
assert result['run'].endswith('42057920798') and '8370C' in result['machine']['cpu']
p=result['stages']
assert p['corpus']=='wikidata' and p['threads']==1 and p['rounds']==5
def intervals(pairs,t):
    z=list(map(math.log,pairs))
    m=statistics.fmean(z)
    d=t*statistics.stdev(z)/math.sqrt(len(z))
    return [round(math.exp(v),4) for v in (m,m-d,m+d)]
a,b=[p['arms'][k]['rounds_ns_per_byte']['scan'] for k in ['head','base']]
scan=intervals([x/y for x,y in zip(a,b,strict=True)],2.776)
print('Intel 8370C scan',scan,'from five pairs, using two repeats within each run')
assert scan==p['change']['scan']
r=[json.loads(l) for l in git('show',store+':pr-raw/'+merge+'.jsonl').splitlines()]
def wall(arm):
    return {x['round']:x['wall'] for x in r if x['corpus']=='wikidata' and x['arm']==arm and x['threads']==1 and not x['err']}
a,b=map(wall,result['arms'])
assert len(a)==10 and a.keys()==b.keys()
print('Separate one-thread wall observations, 10 pairs',intervals([a[k]/b[k] for k in a],2.262))
