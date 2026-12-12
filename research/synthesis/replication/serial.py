import csv,statistics as st,sys
for name in sys.argv[1:]:
    g={}
    for row in csv.DictReader(open(name),delimiter='\t'):
        assert row['fold']=='9775254206421024466'
        if row['h']=='16':
            g.setdefault(int(row['round']),{})[int(row['mode'])]=row
    diffs=[]
    for v in g.values():
        x,y=v[0],v[1]
        def walk(a):return sum(float(a[k]) for k in ('produce','order','trim'))
        def whole(a):return float(a['ms'])
        diffs.append([whole(y)/whole(x),whole(x)-whole(y),walk(x)-walk(y),(whole(x)-walk(x))-(whole(y)-walk(y)),walk(y)/walk(x)])
    print(name.split("/")[-1])
    for k,r in zip(['wall trial/control','wall saving ms','writer saving ms','other saving ms','writer ratio'],zip(*diffs)):
        ref=1 if '/' in k or 'ratio' in k else 0
        print(k,'median %.4f range %.4f..%.4f below %d %d/%d'%(st.median(r),min(r),max(r),ref,sum(x<ref for x in r),len(r)))
