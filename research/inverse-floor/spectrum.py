"""Read single-build spectral supply and complete validation totals."""
import csv
from collections import Counter, defaultdict
import sys
q=defaultdict(Counter)
with open(sys.argv[1]) as f:
    for x in csv.DictReader(f,delimiter='\t'):
        k=int(x['k'])
        q[k].update({a:int(v) for a,v in x.items() if a!='k'})
print("k d trails flat d+guard half+map forced ambiguous ambiguous_classes contiguous_classes contiguous_mass")
for k,x in sorted(q.items()):
    assert x['block']==431*216 and x['n']==209706557
    print(k,x['d'],x['trails'],x['flat'],x['d']+431*(k-1),
        x['half']+12*x['d'] if k>4 else '-',
        *(x[z] for z in 'forced ambiguous multi contig_classes contig_mass'.split()))
x=q[32]
print('all levels, ms',round(x["build_ns"]*1e-6,4),'16 flat%, 16+pair%, 32 flat%, 32 class fraction%, predicted mass%')
print(*(round(100*v/x['n'],4) for v in [x['half'],x['half']+12*x['d'],x['flat'],x['d'],x['contig_mass']]))
