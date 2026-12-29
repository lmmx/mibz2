"""Join *written* decisions to the immutable inventory by source spans.

No keyword confers a verdict. Several readings can touch one fence, figure
or paragraph. Preserve all. Run with --find REGEXP to inspect original text.
"""
import argparse,collections,csv,re,sys
from pathlib import Path
from functools import cache
from urllib.parse import quote

csv.field_size_limit(sys.maxsize)
A=Path(__file__).resolve().parent
I=A/'inventory'
R=A.parents[1]
BASE='https://github.com/lmmx/mibz2/blob/'
PIN='cb1d3f1beb1ce35c269798c526f4488a40e6f488'
SHIP='5678c94bf682455c91e78ab06d4fd605a5ea2119'
def url(p):
    if p.startswith('https://'):return p
    if (R/p).is_dir():return BASE.replace('/blob/','/tree/')+PIN+'/'+p
    if p.startswith('@'):return '../'+p[1:]
    return BASE+(SHIP if p.startswith(('src/','python/','tests/','examples/')) else PIN)+'/'+quote(p,safe='/#.-_')
def location(p):
    if p.startswith(('https://','@')):return p
    m=re.fullmatch(r'(.*):(\d+)(?:-(\d+))?',p)
    return m[1]+'#L'+m[2]+('-L'+m[3] if m[3] else '') if m else p
def source(p):
    if p.startswith(('Cargo.','docs/','pyproject.')):return p
    if p in ['README','CHANGELOG']:return p+'.md'
    if p.startswith(('src/','python/','research/','docs/')) or p=='zensical.toml':return p
    return 'docs/site/'+p+'.md'
@cache
def nlines(f):
    return len(f.read_bytes().splitlines())

def refs(s):
    paths=list(map(location,s.split()))
    assert paths
    for p in paths:
        if p.startswith('https://'):continue
        base,sep,anchor=p.partition('#')
        f=A/base[1:] if base.startswith('@') else R/base
        assert f.exists(),p
        if sep and anchor.startswith('L') and f.is_file():
            assert int(anchor.split('L')[-1])<=nlines(f),p
    return paths
def human(paths):
    return ' · '.join('['+p.split('/')[-1].replace('#L',':')+']('+url(p)+')' for p in paths)
def load():
    d=collections.defaultdict(list)
    with (I/'decisions.tsv').open('w') as out:
        w=csv.writer(out,delimiter='\t',lineterminator='\n')
        w.writerow('decision source position scope patch basis witness finding'.split())
        for p in sorted((A/'review').glob('*.claims')):
            md=['# '+p.stem.replace('-',' ').title(),'',
                'Locations refer to the public snapshot. Each row addresses the specific proposition in the finding. A check of one route does not generalise to other builds. Read record rows as provenance only.','']
            n=0
            for l in p.read_text().splitlines():
                if not l or l[0]=='#':continue
                if l[0]=='%':
                    f=source(l[1:])
                    lines=len((R/f).read_text().splitlines())
                    md += ['## ['+l[1:]+']('+url(f)+')','','| Lines | Decision | Evidence | Independent check or scope |','|---|---|---|---|']
                    continue
                span,status,scope,patch,basis,probe,finding=l.split('|')
                assert status in ('keep','qualify','replace','record','open','add','navigate'),l
                assert scope in ('ship','math','edition','archive','model','experiment','ops','media','external','build'),l
                n+=1
                u,v=map(int,span.split('-')) if '-' in span else (int(span),)*2
                assert 0<u<=v<=lines,(p,f,l,lines)
                for num in patch.split(','):
                    assert num=='-' or list((A/'patches').glob(num+'-*')),(p,num)
                ident=p.stem+'-'+str(n).zfill(3)
                address=location(f+':'+span)
                facts,checks=refs(basis),refs(probe)
                w.writerow([ident,address,status,scope,patch,' '.join(facts),' '.join(checks),finding])
                d[f].append((u,v,ident,status,patch,finding))
                md.append(f'| [{span}]({url(address)}) | **{status}** · {scope}'+(f' · {patch}' if patch!='-' else '')+f'<br>{finding} | {human(facts)} | {human(checks)} |')
            p.with_suffix('.md').write_text('\n'.join(md)+'\n')
    return d

def units(names):
    for name in names:
        for r in csv.DictReader((I/(name+'.tsv')).open(),delimiter='\t'):
            path,pos=r['source'].split('#L')
            a=int(pos.split('-L')[0]);z=int(pos.split('-L')[-1])
            yield name,path,a,z,r
def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--find',help="match source, original text or decision")
    ap.add_argument('--gaps',action='store_true')
    args=ap.parse_args()
    d=load()
    counts=collections.Counter()
    lost=collections.defaultdict(list)
    seen=collections.Counter()
    with (I/'review-index.tsv').open('w') as f:
        writer=csv.writer(f,delimiter='\t',lineterminator='\n')
        writer.writerow('input id source decisions'.split())
        for name,path,a,z,r in units(['edition','dated','blog-10','blog-11','blog-12','python','rustdoc-candidates','lean','asset']):
            matched=[(k,t,p,n) for u,v,k,t,p,n in d.get(path,[]) if u<=z and v>=a]
            ids=' '.join(m[0] for m in matched)
            counts[name,bool(matched)]+=1
            seen[r['id']]+=1
            if not ids and name=='edition':lost[path].append(a)
            writer.writerow([name,r['id'],r['source'],ids])
            if args.find and re.search(args.find,' '.join([r['id'],r['source'],r['text'],ids,' '.join(m[3] for m in matched)]),re.I):
                print(r['id'],r['source'],r['text'])
                for k,t,p,n in matched:print(' ',k,t,p,n)
                if not ids:print('  No span judgment. Consult the applicable surface or archive ledger.')
    if args.find:return
    print('Span decisions',sum(map(len,d.values())),'source IDs',len(seen),'duplicates',sum(v-1 for v in seen.values()),counts)
    if args.gaps:
        for p,g in lost.items():print(p,len(g),','.join(map(str,g[:30])))
if __name__=='__main__':main()
