import csv,sys
rows=[{k:int(v) for k,v in r.items()} for r in csv.DictReader(open(sys.argv[1]))]
assert len(rows)==6219 and sum(r['m'] for r in rows)==593091560
for k in (0,4,8,16,32):
    for j in (1,2,3,4,0):
        a=[r for r in rows if r['k']==k and (not j or r['step']==j)]
        total=lambda col:sum(r[col] for r in a)
        print(k,j,len(a),*[total(c) for c in ('m','arcs','r','eruns','added','moved','chunks','repeats','searches','probe','packets','runs','next')],*[max(r[c] for r in a) for c in ('depth','stack')],*[round(total(c)/1e6,2) for c in ('lift_ns','stop_ns','old_ns')])
