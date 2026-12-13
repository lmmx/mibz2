import csv, statistics as st
p={}
for row in csv.reader(open('price.csv')):
    if row[0]=='table':
        print(','.join(row))
        continue
    _,a,k,y,c=row
    p.setdefault(a,{})[int(k)]=float(y)
for a in sorted(p):
    ctrl=p['base10']
    t=p[a];assert len(t)==len(ctrl)
    q=[t[k]/ctrl[k] for k in t]
    print(a,'ms',round(st.median(t.values()),3),'ratio',*(round(f(q),4) for f in (min,st.median,max)),'wins',sum(r<1 for r in q),'of',len(q))
q={}
for row in csv.reader(open('split.csv')):
    if row[0]=='book':
        print(','.join(row))
        continue
    assert row[-2:]==['15148086','5682374012466702334']
    q.setdefault(row[0],[]).append(list(map(float,row[2:-2])))
for tag, cols in sorted(q.items()):
    print(tag,*(round(st.median(c),4) for c in zip(*cols)))
