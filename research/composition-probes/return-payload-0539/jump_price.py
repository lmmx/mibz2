import csv,gzip,sys,statistics as st,collections
def report(path):
    data=collections.defaultdict(lambda:collections.defaultdict(collections.Counter))
    with gzip.open(path,'rt') if path.endswith('.gz') else open(path) as f:
        for r in csv.DictReader(f):
            if r['round']=='0':continue
            data[int(r['arm'])][int(r['round'])].update({k:int(v) for k,v in r.items() if k in ['ns','wire','cut','all','m']}|{'blocks':1})
    for i,by in sorted(data.items()):
        assert len(by)==10 and all(a['blocks']==117 for a in by.values())
        md={k:st.median(t[k] for t in by.values()) for k in by[1]}
        cut=md['cut']/md['m']
        ratio=st.median(row['ns']/data[0][r]['ns'] for r,row in by.items())
        extra=st.median((row['ns']-data[0][r]['ns'])/row['m'] for r,row in by.items())
        anchored=(ratio-1)*.294
        print(i,md,'coverage',round(cut,4),'ratio',round(ratio,4),'raw extra',round(extra,4),'anchored',round(anchored,4),'net low/high',round(cut*2-anchored,4),round(cut*3.6-anchored,4))
for p in sys.argv[1:]:report(p)
