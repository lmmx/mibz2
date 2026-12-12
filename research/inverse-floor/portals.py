from collections import Counter
import csv,sys
from pathlib import Path
prior={int(x["block"]):x for x in csv.DictReader(open(Path(__file__).with_name("spectrum.tsv")),delimiter="\t") if x["k"]=="32"}
s=Counter()
for row in csv.DictReader(open(sys.argv[1]),delimiter="\t"):
    r={k:int(v) for k,v in row.items()}
    ref=prior[r["block"]]
    for a,b in (("dW","d"),("trails","trails"),("store","flat")):
        assert r[a]==int(ref[b])
    assert r['piecewise']==r['new']+r['chains']
    s.update(r)
assert s['n']==209706557 and s['block']==431*216
print(dict(s))
print('port vertex %, arc %, spelling %, added table bytes before and after coalescing, old lookup x8')
print(round(100*s['vertices']/s['dW'],4),round(100*s['arcs']/s['dW'],4),round(100*s['store']/s['n'],4),12*s['arcs'],12*s['piecewise'],8*s['old'])
