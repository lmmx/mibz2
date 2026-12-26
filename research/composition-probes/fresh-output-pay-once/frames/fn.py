import re,sys
# self instructions by function, inlined code charged to the function it is in
def load(p):
    fn={};names={};cur=None;skip=False
    for l in open(p):
        l=l.rstrip('\n')
        if l.startswith('fn='):
            m=re.match(r'fn=\((\d+)\)(?: (.*))?',l); 
            if m[2]: names[m[1]]=m[2]
            cur=names[m[1]]
        elif l.startswith('cfn='):
            m=re.match(r'cfn=\((\d+)\)(?: (.*))?',l)
            if m[2]: names[m[1]]=m[2]
        elif l.startswith('calls='): skip=True
        elif l and (l[0].isdigit() or l[0] in '+-*'):
            if skip: skip=False; continue
            q=l.split()
            if len(q)>1: fn[cur]=fn.get(cur,0)+int(q[-1])
    return fn
n=int(sys.argv[1]); c=[]
def k(s): s=re.sub(r"'\d+$",'',s); s=re.sub(r"::<(true|false)>","",s); s=re.sub(r', &mut \[&mut \[u8; 2048\]\]|, \[&mut \[u8; 2048\]\]|, mibz2::open::out_tail_tour::Back|, \[u8\]','',s); return s.replace('emit_pages','emit').split('::{closure')[0][:90]
for p in sys.argv[2:]:
    d={}
    for a,b in load(p).items(): d[k(a)]=d.get(k(a),0)+b
    c.append(d)
print('total a block',[round(sum(d.values())/n) for d in c])
keys=sorted({x for d in c for x in d},key=lambda x:-abs(c[-1].get(x,0)-c[1].get(x,0)))
for x in keys[:22]: print('%9.0f %9.0f %9.0f  %+8.0f  %s'%(*[d.get(x,0)/n for d in c],(c[-1].get(x,0)-c[1].get(x,0))/n,x))
