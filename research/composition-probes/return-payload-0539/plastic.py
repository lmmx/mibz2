"""Exact locations from measured edges, live slots and occupied tape."""
import sys,csv
a=[{k:int(x) for k,x in v.items()} for v in csv.DictReader(open(sys.argv[1])) if v['round']=='0' and int(v['m'])]
for name,addr in [('capacity',lambda v:4*(17*v['strips']+12)),('live',lambda v:4*(5*v['strips']+4*(v['nodes']+1)))]:
    assert min(5*v['strips'] for v in a)>=1024
    total=sum(v['tape'] for v in a)
    over=sum(min(v['tape'],max(0,4*v['m']-addr(v))) for v in a)
    print(name,'blocks',len(a),'start',sum(map(addr,a)),'tape',total,'overlap',over,'fraction',over/total,
          'excess',total-over,'peak start',max(map(addr,a)))
