"""Regenerate the source ledger in the unpatched research checkout. No network."""
from pathlib import Path
import re, hashlib, subprocess, csv, json, collections, ast, html
R=Path(__file__).resolve().parents[2]
A=Path(__file__).parent.resolve()
O=A/'inventory'
O.mkdir(exist_ok=True)
def git(*args):
    return subprocess.check_output(['git',*args],cwd=R).decode().splitlines()
def tsv(name,head):
    f=open(O/(name+'.tsv'),'w',newline='')
    w=csv.writer(f,delimiter='\t',lineterminator='\n')
    w.writerow(head.split())
    return lambda *args: w.writerow(args)
def clean(s):return ' '.join(s.split())
def digest(b):return hashlib.sha256(b).hexdigest()
def link(path,start,end):
    return path+'#L'+str(start)+('-L'+str(end) if end>start else '')
tag='5678c94bf682455c91e78ab06d4fd605a5ea2119'
pin='cb1d3f1beb1ce35c269798c526f4488a40e6f488'
files=git('ls-tree','-r','--name-only',pin,'docs/site','README.md','CHANGELOG.md','python/mibz2','src','research/lean-bwt/LeanBwt')
things=tsv('files','file bytes sha256 scope units')
assets=tsv('media','source line type description_or_path')
decl=tsv('declarations','source kind signature')
links=tsv('citations','source line text destination')
claims={}
counts=collections.Counter()
identities=collections.Counter()
classes={
'P':'Python|mibz2\\.|BZ2Decompressor|readline|readinto|verified|PyPI|abi3|TextIO|GIL',
'E':'checksum|CRC|ErrorKind|truncat|malformed|refus|trailing data|invaliddata|randomised',
'D':'parallel_in_memory|decode_parallel|whole.output|whole.block|direct placement|pooled|block magic|marker|magic scan',
'S':'StreamDecoder|BzReader|slot[s]?\\b|scanner|workers?|thread count|Plan::|BufRead|fill_buf|BlockGuard',
'H':'Huffman|selector|codebook|bit buffer|SymBuf|EOB|canonical code',
'M':'MTF|RUNA|RUNB|move.to.front|run record|RLE2|rank queue|Pass 1|retained.rank',
'B':'rotation|BWT|\\bLF\\b|Last.to.First|last column|first column|Ψ|permutation',
'I':'Rauzy|induction|eliminat|first.return|strip|join|WordIET|interval exchange|kept row|thick run|thin run',
'W':'dictionary|word code|wiring|link[s]? array|packed link|seal(ed|ing)|edge table',
'T':'chase|tour|anchor|lanes?|segment|courier|prefetch|memory.level|pointer.chas|T.vector|cache miss',
'F':'spelling|settle|RLE1|quartet|evacuation|count byte',
'R':'Cells|OpenCells|admission|fallback|default|AVX|SIMD|NEON|PCLMUL|kernel|Cargo|dispatch',
'L':'Lean|theorem|proved|proof|formali[sz]|MIR|Anneal|sorry|lemma',
'V':'benchmark|speed|performance|throughput|time[s]? faster|slower|[GMK]i?B(/s| per)|latency|[0-9]%|cycles?|[0-9] (ms|ns|µs)|ratio|headroom|i9|cache|[0-9]×|timing|memory use',
'G':'swarm|frontier|claim[s]?\\b|agent|workstation|queue|coordinator|CI\\b|workflow|deploy|release',
}
classes={k:re.compile(v,re.I) for k,v in classes.items()}
def themes(s):return ''.join(k for k,v in classes.items() if v.search(s))
def units(lines,txt):
    i=0
    while i<len(lines):
        l=lines[i];start=i;i+=1
        if not l.strip():continue
        m=re.match(r'^\s*(`{3,}|~{3,})(.*)$',l)
        if m:
            while i<len(lines) and not lines[i].strip().startswith(m[1]):i+=1
            i=min(i+1,len(lines))
            yield start+1,i,'fence:'+m[2].strip(),clean(' '.join(lines[start:i]))
            continue
        if '<svg' in l:
            while '</svg>' not in lines[i-1] and i<len(lines):i+=1
            b=' '.join(lines[start:i])
            yield start+1,i,'svg',clean(' '.join(re.findall('aria-label="([^"]*)"',b))+' '+re.sub('<[^>]*>',' ',b)) or digest(b.encode())
            continue
        if l.startswith('#'):
            yield i,i,'heading',l.strip()
            continue
        if l.strip().startswith('|'):
            if not re.fullmatch(r'[| :\-]+',l.strip()):
                yield i,i,'table',clean(l)
            continue
        if l.startswith('![') or '<img ' in l or '<video ' in l:
            yield i,i,'picture',clean(l)
            continue
        if l.strip()=='$$':
            while i<len(lines) and lines[i].strip()!='$$':i+=1
            i=min(i+1,len(lines))
            yield start+1,i,'formula',clean(' '.join(lines[start:i]))
            continue
        if re.match('^\\s*(<|---|:::)',l):
            yield i,i,'markup',clean(l)
            continue
        while i<len(lines) and lines[i].strip() and not re.match(r'^\s*(?:[|#<>`~]|!\[|[-*+] |\d+\. |\$\$|---)',lines[i]):i+=1
        paragraph='\n'.join(lines[start:i])
        for m in re.finditer(r'.+?(?:[.!?](?=\s+[A-Z0-9*`\[$“])|\Z)',paragraph,re.S):
            a=start+paragraph.count('\n',0,m.start()+len(m[0])-len(m[0].lstrip()))+1
            b=start+paragraph.count('\n',0,m.end())+1
            if clean(m[0]): yield a,b,'prose',clean(m[0])
for path in files:
    p=R/path
    b=p.read_bytes()
    typ=p.suffix
    scope='edition'
    if '/blog/2026' in path or path=='CHANGELOG.md':scope='dated'
    if '/assets/' in path or typ=='.html':scope='asset'
    lines=[]
    if typ in {'.md','.rs','.lean','.py','.pyi','.vtt','.js','.html','.svg'}:
        lines=b.decode().splitlines()
    block=[]
    if typ=='.rs':
        scope='rustdoc-candidates'
        for j,l in enumerate(lines,1):
            if re.match(r'^\s*pub (?:unsafe )?(?:const )?(?:async )?(fn|struct|type|enum|trait|mod|use|static|const) ',l):decl(link(path,j,j),'rust-source',clean(l))
        lines=[re.sub('^\\s*//[/!] ?','',l) if re.match('^\\s*//[/!]',l) else '' for l in lines]
    if typ=='.lean':
        scope='lean'
        for j,l in enumerate(lines,1):
            if re.match(r'^(?:@\[.*?\] )?(?:noncomputable )?(?:private )?(theorem|lemma|def|structure|abbrev|axiom|inductive|instance) ',l):decl(link(path,j,j),'lean',clean(l))
        lines=[l if re.match(r'^(?:@\[.*?\] )?(?:noncomputable )?(?:private )?(theorem|lemma|def|structure|abbrev|axiom|inductive|instance) ',l) or l.startswith(('/-','--')) else '' for l in lines]
    if typ in ('.py','.pyi'):
        scope='python'
        tree=ast.parse(b)
        for n in ast.walk(tree):
            if isinstance(n,(ast.FunctionDef,ast.ClassDef)):decl(link(path,n.lineno,n.end_lineno),'python',n.name)
    if typ in ('.js','.html','.svg','.vtt'):
        for j,l in enumerate(lines,1):
            if typ=='.vtt' or re.search(r'aria-label|caption|title=|<figure|\.textContent|innerHTML|<img ',l):
                assets(path,j,typ,clean(l)[:500])
        if typ=='.html':
            lines=[html.unescape(re.sub('<[^>]*>',' ',l)) for l in lines]
        if typ!='.vtt': block=[(j,j,typ,clean(l)) for j,l in enumerate(lines,1) if clean(l)]
    if typ=='.md':
        for j,l in enumerate(lines,1):
            for m in re.finditer(r'\[([^\]]*)\]\(([^)]+)\)',l):links(path,j,m[1],m[2])
            for m in re.finditer(r'(?:!\[[^\]]*\]\(([^)]+)\)|(?:src|poster)="([^"]+)"|aria-label="([^"]+)")',l):
                assets(path,j,'embedded',next(x for x in m.groups() if x))
    if not block and lines:block=list(units(lines,path))
    if typ not in {'.md','.py','.pyi','.lean','.rs'}:assets(path,0,'asset',digest(b))
    things(path,len(b),digest(b),scope,len(block))
    if not block:continue
    key='blog-'+p.name[5:7] if '/blog/2026' in path else scope
    if key not in claims:claims[key]=tsv(key,'id source kind section evidence_keys text')
    section='';last=None
    for a,z,k,s in block:
        if k=='heading':section=s.lstrip('# ')[:100]
        uid=digest((path+'|'+str(a)+'|'+str(z)+'|'+s).encode())[:14]
        identities[uid]+=1
        if identities[uid]>1:uid+="."+str(identities[uid])
        counts[key]+=1
        if k=='svg':assets(path,a,k,s)
        claims[key](uid,link(path,a,z),k,section,themes(s+' '+section) or '-',s)
print(counts,sum(counts.values()))
