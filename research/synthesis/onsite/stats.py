import csv,statistics as st,sys
groups={}
for x in csv.DictReader(open(sys.argv[1])):
    if int(x['round'])==0:continue
    groups.setdefault(int(x['workers']),{}).setdefault(int(x['round']),{})[x['arm']]=x
for w,rr in groups.items():
    for arm in ('tour','borrow','short'):
        for ref in ('open','tour','borrow'):
            if arm==ref:break
            for col in ('ms','cpu'):
                ratios=[float(v[arm][col])/float(v[ref][col]) for v in rr.values()]
                print(w,col,arm+'/'+ref,'paired %.4f range %.4f..%.4f below %d/%d'%(st.median(ratios),min(ratios),max(ratios),sum(x<1 for x in ratios),len(ratios)))
