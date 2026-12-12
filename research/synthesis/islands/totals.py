from collections import defaultdict, Counter
import csv,sys
g=defaultdict(Counter)
for r in csv.DictReader(open(sys.argv[1])):
    n,t,k=map(int,(r['n'],r['t'],r['k']))
    if n<65536 and 'all' not in sys.argv:continue
    s=g[t,k]
    for a,x in r.items():
        if a.endswith('Longest'): s[a]=max(s[a],int(x))
        else: s[a]+=int(x)
for (t,k),v in g.items():
    for a in ['n']:
        assert v['litMass']+v['holeMass']==v[a]
    assert v['holeCount']==v['holeStarts'] and v['litCount']-v['litEmpty']==v['literalStarts']
    print(t,k,*[v[x] for x in 'Fg Lg literalPieces litCount litMass litDistinct litStore litTrie litRev holeCount holeMass holeStore'.split()])
