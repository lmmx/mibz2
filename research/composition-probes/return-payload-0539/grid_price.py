import sys,math,random,statistics as st,json,gzip
from pathlib import Path

def load(path):
    stream=gzip.open(path,'rt') if str(path).endswith('.gz') else open(path)
    hdr=json.loads(next(stream))
    n=hdr['rounds']
    rows=[{} for _ in range(n)]
    checks={}
    for line in stream:
        r=json.loads(line)
        arm,i=r['arm'],r['round']
        if i<0: checks[arm]=r
        else:
            assert arm not in rows[i] and hdr['order'][i][r['pos']]==arm
            rows[i][arm]=r
    assert all(set(row)==set(hdr['arms']) for row in [checks]+rows)
    assert len({(r['used'],r['size'],r['digest']) for row in [checks]+rows for r in row.values()})==1
    return hdr,rows
def ci(values,n=10000,seed=7491):
    rng=random.Random(seed)
    m=len(values)
    res=sorted(sum(rng.choices(values,k=m))/m for _ in range(n))
    return sum(values)/m,res[n//40],res[-n//40-1]
def vector(rows,arm,k):
    return [t[arm][k] for t in rows]
def stats(rows,arm,b):
    def pairs(k):return list(zip(vector(rows,arm,k),vector(rows,b,k)))
    def delta(k):return [x-y for x,y in pairs(k)]
    f=ci(delta('minor'))
    t=ci([math.log(x/y) for x,y in pairs('ns')])
    return [st.median(vector(rows,arm,'ns'))/1e6,
            st.median([x/y for x,y in pairs('ns')]),*map(math.exp,t),
            st.mean(vector(rows,arm,'minor')),*f,
            st.median(vector(rows,arm,'rss'))/1024,
            st.median(vector(rows,arm,'rss'))/st.median(vector(rows,b,'rss')),
            st.mean(delta('sys'))*1e3,st.mean(delta('usr'))*1e3]
def score(path):
    h,rows=load(path)
    print(Path(path).name,h['corpus'],h['copies'],h['rounds'],h['layout'],h['workers'])
    print('vs arm ms medRatio geoRatio lo hi minor dMinor lo hi peakMiB peakRatio dSysMs dUsrMs')
    for i,b in enumerate(h['arms']):
        for a in ([b] if i==0 else [])+h['arms'][i+1:]:
            print(b,a,*[f'{x:.5f}' for x in stats(rows,a,b)])
if __name__=='__main__':
    for p in sys.argv[1:]: score(p)
