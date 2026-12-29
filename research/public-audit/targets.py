"""Resolve every delivered repository locator to an object at the cited revision.
A resolved locator alone is not corroboration. Run inside the isolated clone.
"""
import collections, csv, re, subprocess
from urllib.parse import urlsplit,unquote
from pathlib import Path
A=Path(__file__).resolve().parent
out=A/'inventory'
refs={
 'master':'cb1d3f1beb1ce35c269798c526f4488a40e6f488',
 'evidence':'e9c79a00e281b4e285669cf3a2bdac055ed39603',
 'observatory/intention':'bab2c5a722d6b83c69b1b17192157a184792b21c',
 'observatory/health':'62a10d6048772948781c8904e3c7fa0d1d62e3e5',
}
def locator(h):
    parsed=urlsplit(h)
    m=re.fullmatch(r'/lmmx/mibz2/(blob|tree|commit)/(.+)',unquote(parsed.path))
    if parsed.hostname!='github.com' or not m:return
    mode,tail=m.groups()
    pieces=tail.strip('/').split('/')
    cutoff={'swarm':3,'research':2,'docs':2,'observatory':2}.get(pieces[0],1)
    key='/'.join(pieces[:cutoff])
    name=refs.get(key,key if cutoff==1 else 'origin/'+key)
    if not re.fullmatch(r'[\w.\-/]+',name):return
    return mode,name,'/'.join(pieces[cutoff:]),unquote(parsed.fragment)
def batch(values):
    vals=sorted(set(values))
    output=subprocess.check_output(['git','cat-file','--batch-check'],input=''.join(s+'\n' for s in vals),text=True)
    return {x:y.rsplit(' ',2) if not y.endswith(' missing') else [] for x,y in zip(vals,output.splitlines(),strict=True)}
def main():
    entries=[]
    for r in csv.DictReader((out/'delivered-links.tsv').open(),delimiter='\t'):
        target=locator(r['href'])
        if target:entries.append((r,*target))
    commits=batch([rev+'^{commit}' for r,mode,rev,p,a in entries])
    rvs={k.split('^')[0]:v[0] for k,v in commits.items() if v}
    objs=batch([rvs[rev]+':'+p for r,m,rev,p,a in entries if rev in rvs and p])
    hist=collections.Counter()
    cache={}
    proc=subprocess.Popen(['git','cat-file','--batch'],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    def lines(oid):
        if oid not in cache:
            proc.stdin.write((oid+'\n').encode());proc.stdin.flush()
            n=int(proc.stdout.readline().split()[-1])
            cache[oid]=proc.stdout.read(n+1)[:-1].decode(errors='replace').splitlines()
        return cache[oid]
    with (out/'targets.tsv').open('w') as f:
        w=csv.writer(f,delimiter='\t',lineterminator='\n')
        w.writerow(['page','section','label','destination','resolved_commit','object','result','line_preview'])
        for row,mode,rev,p,a in entries:
            sha=rvs.get(rev,'')
            data=objs.get(sha+':'+p,[])
            status='ref-unavailable' if not sha else 'commit' if not p else 'path-unavailable'
            preview=''
            if data:
                status=data[1]
                m=re.fullmatch(r'L([0-9]+)(?:-L?([0-9]+))?',a)
                if m and status=='blob':
                    src=lines(data[0]);x,y=int(m[1]),int(m[2] or m[1])
                    if 1<=x<=y<=len(src):
                        status='line-in-bounds'
                        preview=' '.join(src[x-1].split())[:240]
                    else:status='line-out-of-bounds'
                elif a:status+='-anchor-unchecked'
                if mode=='blob' and data[1]!='blob':status='file-link-to-tree'
            hist[status]+=1
            w.writerow([row['url'],row['target'],row['text'],row['href'],sha,data[0] if data else '',status,preview])
    proc.stdin.close();proc.wait()
    print(len(entries),'references',len(commits),'revisions',len(rvs),'resolved',hist)
    print('Unresolved',sorted(set(rev for r,m,rev,p,a in entries if rev not in rvs))[:40])
if __name__=='__main__':main()
