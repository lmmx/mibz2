from collections import defaultdict
import csv
import sys
vals=defaultdict(list)
def key(r):
    return r['block'],r['k'],r['policy'],r['reverse']
for r in csv.DictReader(open(sys.argv[1] if len(sys.argv)>1 else 'actual.csv')):
    a={k:int(v) for k,v in r.items()};vals[key(a)].append(a)
sets=defaultdict(list)
for (b,k,p,f),g in vals.items():
    sets[k,p,f].append(g)
    assert [t['round'] for t in g]==list(range(len(g)))
print('k mode flip blocks rounds visits strips units hcat vcat hterms vterms aligned accepted compared')
for (k,p,f),groups in sorted(sets.items()):
    def total(tag,last=False):return sum(g[-1][tag] if last else sum(u[tag] for u in g) for g in groups)
    print(k,p,f,len(groups),max(map(len,groups)),
          *[total(tag,True) for tag in ('after','names','nextunits')],
          *[total(tag) for tag in ('hnodes','vnodes','hterms','vterms','align','allowed','compare')])
for (k,p,f),groups in sorted(sets.items()):
    if p!=2 or (k==1 and f==2):continue
    print('k policy flip',k,p,f)
    print('round eligible before strips arrival mass align visits strips units')
    for h in range(max(map(len,groups))):
        def act(tag):return sum(g[h][tag] for g in groups if len(g)>h)
        def total(tag):return sum(g[min(h,len(g)-1)][tag] for g in groups)
        print(h,sum(len(g)>h for g in groups),act('n'),act('r'),act('calls'),act('mass'),act('align'),*[total(x) for x in ('after','names','nextunits')])
