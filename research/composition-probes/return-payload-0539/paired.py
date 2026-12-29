import csv,gzip,subprocess,sys,statistics as st,io,hashlib
from pathlib import Path
from prices import load
w=Path(sys.argv[1])
name=sys.argv[2]
dest=Path(sys.argv[3])
corpus=sys.argv[4] if len(sys.argv)>4 else 'train'
control=sys.argv[5] if len(sys.argv)>5 else 'stock'
dest.mkdir(exist_ok=False)
for arm in (control,name):
    print(arm,hashlib.sha256((w/(arm+'-probe')).read_bytes()).hexdigest())
ratios=[]
for i in range(6):
    data={}
    expected=None
    for arm in ([control,name] if i%2==0 else [name,control]):
        raw=subprocess.check_output(['taskset','-c','2',w/(arm+'-probe'),w/(corpus+'.bz2'),w/(corpus+'.ref'),'4'])
        p=dest/f'{i}-{arm}.csv.gz'
        p.write_bytes(gzip.compress(raw,mtime=0))
        rows=list(csv.DictReader(io.StringIO(raw.decode())))
        skip={'pages'} if name in ('c2','c3') else set()
        if name.startswith('fh'):skip.update(('long','finallong'))
        if name.startswith('d'):skip.update(('steps','tape','common'))
        witness=[tuple(row[k] for k in list(row)[11:34]+['len'] if k not in skip) for row in rows]
        if expected is None:expected=witness
        else:assert witness==expected
        data[arm]=load(p)
        assert len(data[arm])==4
    def price(a,k):
        return st.median(r[k] for j,r in data[a].items() if j)
    ratios.append({k:price(name,k)/price(control,k) for k in ('setup','induce','seal','wire','build','constructor','program','emit','whole')})
    print(i,' '.join(f'{k}={v:.5f}' for k,v in ratios[-1].items()))
print('median',' '.join(f'{k}={st.median(a[k] for a in ratios):.5f}' for k in ratios[0]))
r=[{k:int(v) for k,v in a.items()} for a in rows if a['round']=='0' and int(a['m'])]
tape=sum(a['tape'] for a in r)
overlap=sum(min(a['tape'],max(0,4*(a['m']-17*a['strips']-12))) for a in r)
print(len(r),'tape',tape,'overlap',overlap,'ratio',overlap/tape,'links',sum(a['m']*4 for a in r))

if name.startswith('d'):
    for a in (control,name):
        print(a,*(f'{k}={data[a][0][k]}' for k in 'steps common tape nodes bands codes'.split()))
