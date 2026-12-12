"""Reconcile non-deterministic, multiworker audit events with full-lap witnesses."""
import csv
import pathlib
import sys

def read(name):
    with open(name) as f:
        return {int(r['block']): r for r in csv.DictReader(f)}
ref=read('projection.csv')
pattern=read('seam.csv')
index={(int(r['primary']),int(r['n'])):i for i,r in ref.items() if i in pattern}
assert len(index)==len(pattern)==233
rows={}
for line in pathlib.Path(sys.argv[1]).read_text().splitlines():
    name,*values=line.strip().split()
    assert name=='seams'
    p,n,b,m,v,q,r,c,f,g,z=map(int,values)
    j=index[p,n]
    assert j not in rows
    assert int(ref[j]['decoded'])==z and int(ref[j]['edits'])==f+g
    assert int(pattern[j]['pattern0'])+int(pattern[j]['pattern1'])==f
    assert sum(int(pattern[j]['pattern'+str(t)]) for t in range(2,16))==g
    rows[j]=[j,*map(int,values)]
assert rows.keys()==pattern.keys()
w=csv.writer(sys.stdout,lineterminator='\n')
w.writerow('block,primary,n,bands,retained,dictBytes,comparisons,wordReads,suffixBands,whole,crossing,decoded'.split(','))
w.writerows(rows[j] for j in sorted(rows))
