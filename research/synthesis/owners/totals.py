import csv,sys
def read(name):
    data=[{k:int(v) for k,v in row.items()} for row in csv.DictReader(open(name))]
    if len(sys.argv)==2:assert len(data)==431*12
    for k in (0,8,32):
        for W in (0,8,16,32):
            rows=[r for r in data if r['k']==k and r['W']==W]
            if not rows:continue
            total=lambda c:sum(r[c] for r in rows)
            assert all(r['n']==r['bytes']+r['via'] and r['copies']==r['shares']+r['repeats'] for r in rows)
            if len(sys.argv)==2:assert total('n')==209700196
            actions=total('literals')+total('copies')
            full=total('storage')+total('book')
            encoded=total('bytes')+8*actions
            print(k,W,len(rows),*[total(c) for c in ('n','edits','splits','zero','probes','base','book','visits','top','old','new','roots','short','shares','pass','groups','members')],max(r['maxgroup'] for r in rows),*[total(c) for c in ('regs','storage','literals','bytes','copies')],actions,encoded,full,*[round(total(c)/1e6,2) for c in ('init_ns','route_ns','owner_ns','place_ns','eval_ns')])
if __name__=='__main__':read(sys.argv[1])
