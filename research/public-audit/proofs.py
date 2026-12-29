"""Resolve the actual Lean site's advertised declarations in the local locked environment.

Generate input on stdout. Pass the resulting Lean output to this script to make
the evidence table. Names that do not resolve are never counted as checked.
"""
from pathlib import Path
import csv,sys,re,collections,hashlib
A=Path(__file__).resolve().parent
I=A/'inventory'
rows=list(csv.DictReader((I/'rendered-lean.tsv').open(),delimiter='\t'))
if len(sys.argv)==1:
    print("import LeanBwt")
    for r in rows:
        print("#print axioms "+r['anchor'])
    sys.exit(0)
text=Path(sys.argv[1]).read_text()
axioms={k:v for k,v in re.findall(r"'([^'\n]+)' depends on axioms: \[([^]]*)\]",text)}
for k in re.findall(r"'([^'\n]+)' does not depend on any axioms",text):axioms[k]='none'
cnt=collections.Counter()
with (I/'axioms.tsv').open('w') as f:
    w=csv.writer(f,delimiter='\t',lineterminator='\n').writerow
    w('page kind declaration source sha256_of_source_lines dependencies assessment'.split())
    for r in rows:
        name=r['anchor']
        dep=axioms.get(name,'unresolved')
        actual=set(re.findall(r'[A-Za-z_.0-9]+',dep))
        result='standard' if actual<=set('propext Classical.choice Quot.sound none'.split()) else 'review'
        u=r['source'].replace('/master/','/cb1d3f1beb1ce35c269798c526f4488a40e6f488/')
        m=re.search(r'/(research/lean-bwt/[^#]+)#L([0-9]+)(?:-L([0-9]+))?',u)
        h=''
        if m:
            file=A.parents[1]/m[1]
            lines=file.read_bytes().splitlines(True)
            a,b=int(m[2]),int(m[3] or m[2])
            assert 1<=a<=b<=len(lines),(name,a,b)
            h=hashlib.sha256(b''.join(lines[a-1:b])).hexdigest()
        cnt[r['kind'],result]+=1
        w([r['page']+'#'+name,r['kind'],name,u,h,' '.join(dep.split()),result])
        if result=='review':print(name,dep)
print('Rendered',len(rows),'distinct names',len(set(r['anchor'] for r in rows)),'read back',len(axioms))
print(cnt)
