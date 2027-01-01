"""Score fresh processes in matched blocks. One bootstrap unit is a process pair."""
import csv,math,statistics as st,random,sys,collections
from pathlib import Path
def load(path):
    groups=collections.defaultdict(lambda:collections.defaultdict(lambda:collections.defaultdict(list)))
    with open(path) as f:
        for r in csv.DictReader(f):
            groups[r['sequence'],r['workers'],r['layout'],r['limit_MiB']][r['arm']][int(r['pair'])].append(r)
    return groups
def price(rows,col):
    ns=[int(r['ns']) for r in rows]
    if col=='first':return ns[0]/1e6
    if col=='later':return st.mean(ns[1:])/1e6
    if col=='sum':return sum(ns)/1e6
    if col=='paid':return (sum(ns)+sum(int(r['free_ns']) for r in rows))/1e6
    if col=='process':return int(rows[0]['process_ns'])/1e6
    return int(rows[0][col])
def ratio(a,b,metric):
    assert a.keys()==b.keys()
    pairs=[(price(a[k],metric),price(b[k],metric)) for k in a]
    r=[math.log(x/y) for x,y in pairs]
    return math.exp(st.mean(r)),r
def ci(logs):
    g=random.Random(42)
    vals=sorted(math.exp(sum(g.choices(logs,k=len(logs)))/len(logs)) for _ in range(10000))
    return vals[249],vals[9749]
def compare(arms,a,b):
    x,y=arms[a],arms[b]
    allr=[r for k in x for r in x[k]]
    if any(r['rc']!='0' for v in [x,y] for rows in v.values() for r in rows):
        return ['failed',a,b,[(v[k][0]['rc']) for v in (x,y) for k in v]]
    for k in x:
        assert [(r['hash'],r['length']) for r in x[k]]==[(r['hash'],r['length']) for r in y[k]]
    line=[a+'/'+b,len(x)]
    for metric in ['first','later','sum','paid','process','minor','sys_us']:
        r,logs=ratio(x,y,metric)
        line.append(f'{r:.4f}')
        if metric in ('later','sum'):
            lo,hi=ci(logs)
            line.append(f'[{lo:.4f},{hi:.4f}]')
    peaks=[st.median(price(rows,'rss_KiB') for rows in v.values()) for v in (x,y)]
    line.extend([f'{peaks[0]/peaks[1]:.4f}',round(peaks[0]/1024,1),round(peaks[1]/1024,1)])
    return line
if __name__=='__main__':
    for fn in sys.argv[1:]:
        print(Path(fn).name)
        print('input w layout limit contrast n first later 95% sum 95% incl_free process faults system rss MiB_A MiB_B')
        for key,arms in load(fn).items():
            for a,b in [('reader','base'),('S','base'),('F','base'),('F','S'),('S','reader'),('F','reader'),('R','base'),('R','S'),('R','reader')]:
                if {a,b}<=arms.keys():print(*key,*compare(arms,a,b))
            if key[0]=='wiki' and key[1]=='0' and key[3]=='0':
                for m,v in sorted(arms.items()):
                    print('#',key[2],m,'median_ms first,later,sum,paid,process; minor,sys_us',
                          *[round(st.median(price(rs,key) for rs in v.values()),3) for key in ('first','later','sum','paid','process','minor','sys_us')])
