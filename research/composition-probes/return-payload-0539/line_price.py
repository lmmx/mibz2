"""Reconcile every snapshot and split fills/evictions by address interval, no elapsed estimate."""
import csv,hashlib,re,sys,subprocess
from pathlib import Path
def apply(w,d,arm):
    t='lines-'+arm
    text=(d/(t+'.txt')).read_text()
    assert re.search('^ok 0 10 [0-9]+ 105300105 fe5074d5654dddc1$',text,re.M)
    counts=[]
    for i,x in enumerate(re.finditer(r'^(interval|final) (\d+) \[([0-9, ]+)\] [0-9a-f]{16}$',text,re.M)):
        assert int(x[2])==i
        c=list(map(int,x[3].split(',')))
        assert len(c)==6 and all(a<=b for a,b in zip(counts,c))
        assert c[4]>=sum(c[1:4]) and c[5]<=c[4]*2
        if x[1]=='interval':assert sum(c[1:4])==(i+1)*2**20
        counts=c
    assert x[1]=='final' and len(counts)==6
    dest=d/(t+'.csv')
    assert not dest.exists()
    rawhash=hashlib.sha256()
    n=0
    with subprocess.Popen(['zstd','-dc',w/(t+'.zst')],stdout=subprocess.PIPE) as trace, subprocess.Popen([w/'replay-lines',d/(t+'.txt')],stdin=subprocess.PIPE,stdout=subprocess.PIPE) as scorer:
        while buf:=trace.stdout.read(1<<20):
            rawhash.update(buf)
            n+=len(buf)
            scorer.stdin.write(buf)
        assert trace.wait()==0
        raw,err=scorer.communicate()
        assert scorer.returncode==0 and not err
    assert rawhash.hexdigest()+'  '+t+'.bin' in (d/(t+'.sha256')).read_text().splitlines()
    assert n==counts[5]*8
    dest.write_bytes(raw)
    print(arm,'checked',n,'bytes',rawhash.hexdigest())
def read(d,a):
    res={}
    for r in csv.DictReader((d/('lines-'+a+'.csv')).open()):
        key=r.pop('policy'),r.pop('owner')
        assert key not in res
        x=res[key]={k:int(v) for k,v in r.items()}
        assert x['dirty_total']==x['dirty_evict']+x['dirty_live']
        x['fill']=x['read_miss']+x['write_miss']
        x['pages']=x['page_first_write']+x['page_first_read']
    for pol in ['lru','lru4','rnd4']:
        rows=[res[pol,k] for k in ('other','output','input')]
        x=res[pol,'total']={k:sum(t[k] for t in rows) for k in rows[0]}
        assert x['live']==16384*20
        assert x['clear_alloc']%64==0
        assert x['pages']==res['lru','total']['pages']
        if pol=='lru':assert x['clear_alloc']==0
        else: assert x['clear_alloc']==res['lru4','total']['clear_alloc']
    return res
def score(d,arms):
    data={a:read(d,a) for a in arms}
    print('policy category arm reads writes demand clear dirty_evict dirty_total first_pages')
    for m in ('lru','lru4','rnd4'):
        for group in ('total','output','other','input'):
            for a in arms:
                t=data[a][m,group]
                print(m,group,a,*[t[v] for v in ('read_miss','write_miss','fill','clear_alloc','dirty_evict','dirty_total','pages')])
        for group in ('total','other'):
            for a,b in [('fr','stock'),('f1','fr'),('fj1','fr'),('fj1','f1')]:
                if a not in data or b not in data:continue
                x,y=data[a][m,group],data[b][m,group]
                print(m,group,a,'/',b,*[f'{k}={x[k]/y[k]-1:+.4%}' for k in ('fill','dirty_total','pages')],*[f'd_{k}={x[k]-y[k]}' for k in ('fill','dirty_total','clear_alloc')])
if __name__=='__main__':
    w,d=map(Path,sys.argv[1:3])
    arms=sys.argv[3:]
    if w!=Path('-'):
        for arm in arms:apply(w,d,arm)
    score(d,arms)
