"""Independent route-index check of real collision witnesses."""
from collections import defaultdict, Counter
from array import array
from sys import byteorder
from hashlib import sha256
from tolls import read
from collision import collision,refine

def consume(f,n):
    d=array('I');d.fromfile(f,n)
    assert d.itemsize==4 and byteorder=='little'
    return d

class Block:
    def __init__(self,f):
        self.i,self.n,k=consume(f,3);self.position=consume(f,self.n)
        self.groups=[];self.label=[-1]*self.n
        for j in range(k):
            z=list(consume(f,consume(f,1)[0]))
            assert 2<=len(z)<=16
            for i,x in enumerate(z):
                assert self.position[x]==self.position[z[0]]+i and self.label[x]==-1
                self.label[x]=j
            self.groups.append(z)

    def extract(self,p):
        self.p=p
        n=self.n;g=self.label
        # Direct equality test in every live source group. Only
        # multiple arrivals into the same live interval can matter.
        ties={}
        for group in self.groups:
            some={}
            for x in group:
                y=x+p
                if y>=n:y-=n
                a=g[y]
                if a>=0:
                    if a in some:
                        first=some[a];ties[x]=y;ties[first]=(first+p)%n
                    else:some[a]=x
        assert ties
        important=ties.keys()|set(ties.values())
        self.nodes=order=sorted(important,key=self.position.__getitem__)
        self.id=label={x:j for j,x in enumerate(order)}
        self.src={g[x] for x in ties}
        self.g=[g[x] for x in order]
        self.f=[label[ties[x]] if x in ties else None for x in order]
        # Complete unused slots via singleton vertices. These extra
        # edges cannot affect any comparison in the tested groups.
        empty_in=sorted(important-set(ties.values()))
        empty_out=sorted(important-ties.keys())
        assert len(empty_in)==len(empty_out)
        for j,(x,y) in enumerate(zip(empty_out,empty_in)):
            self.g.append(len(self.groups)+j)
            self.f[label[x]]=len(self.f)
            self.f.append(label[y])
        assert sorted(self.f)==list(range(len(self.f)))
        self.path={}
        for x in order:
            d=[]
            for s in (p,-p):
                y=(x+s)%n;k=0
                while y!=x and g[y]==g[x]:k+=1;y=(y+s)%n
                d.append(16 if y==x else k)
            self.path[x]=tuple(d)

    def mapped(self,s):
        a=self.position;o=self.nodes
        return {x:a[o[s[j]]] for j,x in enumerate(o) if s[j]!=j}

    def view(self,change,which):
        # Use physical addresses in the *unreduced* group. Source
        # groups without a tie cannot see an exchange of identities.
        g,p,n,a=self.label,self.p,self.n,self.position
        words=[]
        for k in sorted(self.src):
            group=self.groups[k]
            key={}
            for x in group:
                d=self.path.get(x)
                if d is None:
                    d=[]
                    for s in (p,-p):
                        y=(x+s)%n;b=0
                        while y!=x and g[y]==k:b+=1;y=(y+s)%n
                        d.append(16 if y==x else b)
                y=(x+p)%n
                key[x]=(which&1 and d[0],which&2 and d[1],change.get(y,a[y]))
            t=sorted(group,key=key.__getitem__)
            ranks=tuple(t.index(x) for x in sorted(group,key=lambda x:change.get(x,a[x])))
            words.append(ranks)
        return tuple(words)

    def verify(self,x,j):
        tag=[(j&1 and a,j&2 and b) for a,b in map(self.path.get,self.nodes)]
        tag.extend([(0,0)]*(len(self.f)-len(tag)))
        graph=refine(self.g,self.f,tag)
        assert sum(map(len,graph))==x,(self.i,self.p,j,x,sorted(map(len,graph)))
        if x==0:return "full",0,None
        s,t,kind,length=collision(self.g,self.f,tag)
        m=len(self.nodes)
        for v in [s,t]:
            assert sorted(v)==list(range(len(v)))
            assert all(self.g[y]==self.g[z] for y,z in enumerate(v))
            assert v[m:]==list(range(m,len(v)))
        a,b=self.mapped(s),self.mapped(t)
        assert a!=b
        assert self.view(a,j)==self.view(b,j)
        return kind,length,(self.i,self.p,j,sorted(a.items()),sorted(b.items()))

def run():
    modes=["raw","exit","entry","both"];counts=Counter();maximum=Counter()
    obs=defaultdict(list)
    for x in read('refine'):obs[x["i"]].append(x)
    dig=sha256()
    with open("../../target/floor/routeidx.bin","rb") as f,open("proofsets_sample.txt","w") as out:
        for i in range(233):
            d=Block(f)
            for x in obs.pop(d.i,[]):
                d.extract(x["p"])
                for j,name in enumerate(modes):
                    kind,levels,receipt=d.verify(x[name+"_left"],j)
                    if receipt is not None:
                        dig.update(repr(receipt).encode())
                        if not counts[j,kind] or d.i==376 and x["p"]==2:
                            print(kind,levels,receipt,file=out,flush=True)
                    counts[j,kind]+=1
                    maximum[j]=max(maximum[j],levels)
            if (i+1)%25==0:print("through",d.i,flush=True)
        assert not obs and not f.read(1)
    print(sorted(counts.items()),"largest",sorted(maximum.items()),dig.hexdigest())
if __name__=="__main__":run()
