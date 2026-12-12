import csv,sys,statistics as st
d={}
for row in csv.DictReader(open(sys.argv[1])):
    if row['round']=='0':continue
    d.setdefault(int(row['workers']),{}).setdefault(int(row['round']),{})[row['arm']]=float(row['ms'])
for workers,rounds in d.items():
    table=[]
    for rd,g in rounds.items():
        a,b,c,e=g['open'],g['seams'],g['tour'],g['edit']
        table.append([b/a,c/a,e/a,e/c,e/b,e*a/(b*c)])
    for name,z in zip(['seams/open','tour/open','both/open','both/tour','both/seams','interaction'],zip(*table)):
        print(workers,name,'median %.4f range %.4f..%.4f below %d/%d'%(st.median(z),min(z),max(z),sum(x<1 for x in z),len(z)))
