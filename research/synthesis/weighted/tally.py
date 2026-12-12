"""Verify audited band cardinalities against the old independent checker."""
import csv,sys
from collections import Counter
from pathlib import Path
old = list(csv.DictReader(open('../diagonal/audit.csv')))
data = Counter()
out = []
for line in Path(sys.argv[1]).read_text().splitlines():
    tag,*v = line.split()
    assert tag=='level'
    n,r,m,steps,bands,slots,spelling=map(int,v)
    assert steps+bands==slots
    data[(n,m,bands)]+=1
    out.append((n,r,m,steps,bands,slots,spelling))
assert data==Counter(tuple(int(t[x]) for x in ('n','retained','bands')) for t in old)
fields = ['n','thick','retained','steps','bands','slots','spelling']
w=csv.writer(sys.stdout,lineterminator='\n')
w.writerow(fields)
w.writerows(sorted(out))
for v,f in zip(zip(*out),fields): print(f,sum(v),max(v),file=sys.stderr)
