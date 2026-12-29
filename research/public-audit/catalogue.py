"""Check all displayed microbenchmark inputs against the pinned deposit.

The deposit gives rounded medians and paired summaries. It cannot recover
unreported individual observations. Units come from main.rs:185-205 and
the independent corpus walk. A paired timing need not be a substitution.
"""
from pathlib import Path
import csv,io,json,re,hashlib,subprocess,tarfile
A=Path(__file__).resolve().parent
I=A/'inventory'
K=A.parent/'explorations/primitive-catalogue-synthesis/catalogue-kernels'
cat=json.loads((A.parent/'cost-map/results/primitive-catalogue.json').read_text())
def records(path):
    return csv.DictReader(path.open(),delimiter='\t')
summary,=[r for r in records(I/'bundles.tsv') if r['bundle']==cat['evidence_bundle']]
blob=subprocess.check_output(['git','cat-file','blob',summary['git_object']])
assert hashlib.sha256(blob).hexdigest()==summary['sha256']==cat['evidence_sha256']
with tarfile.open(fileobj=io.BytesIO(blob)) as t:
    sample,=[json.load(t.extractfile(n)) for n in t.getnames() if n.endswith('/batch-0000.json')]
vals=sample['samples']
print('Fixture code from sample pin and plan pin compared to entry tree')
for commit in sorted({r['pin'] for r in vals}|{sample['identity']['pin']}):
    print(commit)
    subprocess.run(['git','diff','--quiet',commit,'cb1d3f1b','--',str(K)],check=True)
src=(K/'src/main.rs').read_text()
pairs=dict(re.findall(r'\("([^"]+)", "([^"]+)"\)',src.split('fn verify_exactness')[1].split('for &')[0]))
print(len(pairs),'declared pairs in verify_exactness. One u64 accumulator per arm across blocks.')
tested={i:j for i,j in pairs.items()}|{j:i for i,j in pairs.items()}
obs={(r['variant'],r['build']):r for r in vals}
assert len(obs)==len(vals)==94
oracle=list(records(I/'reconstructed.tsv'))
rows=[r for r in oracle if int(r['n'])>=65536 and int(r['maximal_runs'])*100<int(r['n'])*21]
assert len(rows)==233
s=lambda key:sum(int(r[key]) for r in rows)
den=dict(word64=sum((int(r['maximal_runs'])+63)//64 for r in rows),
         run=s('maximal_runs'),byte=s('n'),sym=s('huff_syms')-s('zero_digits'),
         elem=65536*len(rows),query=4096*len(rows),row=16384*len(rows))
print('Denominators',den)
bad=0
with (I/'primitives.tsv').open('w') as out:
    w=csv.writer(out,delimiter='\t',lineterminator='\n').writerow
    w('arm build track unit denom ms ns_per_unit baseline median_time_ratio compared_in_verify_exactness stages record'.split())
    for e in cat['entries']:
        a=e['arm']
        for mode in ['default','jcc32']:
            r=obs[a,mode]
            assert r['rounds']==9 and r['exact_blocks']==233
            assert r['track']==e['track'] and r['baseline']==e['baseline_arm']
            assert (r['ns_per_step'],r['median_ms'],r['paired_vs_baseline'])==(e['ns_per_unit_'+mode],e['ms_233_'+mode],e['paired_'+mode])
            n=den[e['unit']]
            # ns/step has four decimals. Total milliseconds has three.
            ok=abs(n*r['ns_per_step']/1.e6-r['median_ms'])<=.000501+n*.0000501/1.e6
            if not ok:
                print('unit mismatch',a,mode,n,r['median_ms'],r['ns_per_step'])
                bad+=1
            w([a,mode,r['track'],e['unit'],n,r['median_ms'],r['ns_per_step'],r['baseline'],r['paired_vs_baseline']['median'],tested.get(a,'-'),' '.join(e['stages']),'matches' if ok else 'check unit'])
print('94 cells located. Outside rounding allowance',bad)
print('Not a member of the harness pair list',', '.join(sorted(set(a for a,_ in obs)-set(tested))))
