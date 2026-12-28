"""blocks.py FILE..: each block's place, level, symbols and rows (a plain reader of the bits)"""
import sys
def blocks(d):
    v=int.from_bytes(d,"big"); N=8*len(d)
    s=bin(v)[2:].zfill(N); at=0; lvl=9; out=[]
    get=lambda a,n:int(s[a:a+n],2)
    while at+48<=N:
        if s[at:at+24]==bin(0x425a68)[2:].zfill(24) and at%8==0: lvl=get(at+24,8)-48; at+=32; continue
        m=get(at,48)
        if m==0x177245385090: at+=80; at=(at+7)//8*8; continue
        if m!=0x314159265359: print("garbage at",at); break
        st=at; at+=48+32+1; orig=get(at,24); at+=24
        g=get(at,16); at+=16; used=0
        for i in range(16):
            if g>>15-i&1: used+=bin(get(at,16)).count("1"); at+=16
        ng=get(at,3); ns=get(at+3,15); at+=18; sel=[]; l=list(range(ng))
        for _ in range(ns):
            k=0
            while s[at]=="1": k+=1; at+=1
            at+=1; x=l.pop(k); l.insert(0,x); sel.append(x)
        T=[]
        for _ in range(ng):
            c=get(at,5); at+=5; ls=[]
            for _ in range(used+2):
                while s[at]=="1": c+= 1 if s[at+1]=="0" else -1; at+=2
                at+=1; ls.append(c)
            t={}; code=0
            for n in range(1,21):
                for i,x in enumerate(ls):
                    if x==n: t[format(code,f"0{n}b")]=i; code+=1
                code<<=1
            T.append((t,min(ls)))
        n=0; sy=0; run=0; w=1; done=False
        for x in sel:
            t,mn=T[x]
            for _ in range(50):
                k=mn
                while s[at:at+k] not in t: k+=1
                c=t[s[at:at+k]]; at+=k
                if c==used+1: done=True; break
                sy+=1
                if c<2: run+=(c+1)*w; w*=2
                else: n+=run+1; run=0; w=1
            if done: break
        n+=run
        out.append((st,lvl,sy,n,used)); 
    return out
for f in sys.argv[1:]:
    print(f.split("/")[-1])
    for b in blocks(open(f,"rb").read()): print("  bit %d level %d: %d symbols, %d rows, %d bytes"%b)
