import sys
for f,one,two,four in (('text',4.35,3.04,3.40),('cargo',7.0,4.81,3.685),('rustc',7.0,4.8,3.68)):
    rows=[l.split() for l in open(f'/home/user/mibz2/target/cfe/{f}.blocks') if l.strip()]
    s=[int(r[3]) for r in rows if r[0].isdigit()] if rows[0][0].isdigit() else None
    if s is None: print(rows[:2]); continue
    n=len(s); tot=sum(s)
    for k in (2,4):
        g=[s[i:i+k] for i in range(0,n,k)]
        print(f,'blocks',n,'k',k,'waste factor with dummies %.3f'%(sum(k*max(x) for x in g)/tot), end='; ')
        # leftovers of a pair run alone at the one-lane price
        if k==2:
            c=sum(2*min(x+[0]*(2-len(x)))*two+(max(x)-min(x+[0]*(2-len(x))))*one for x in g)/tot
            print('pair with a single tail %.3f cycles a symbol against %.3f'%(c,two))
        else:
            c=0
            for x in g:
                y=sorted(x+[0]*(4-len(x))); prev=0
                for j,v in enumerate(y): c+= (v-prev)*4*four; prev=v
            print('with dummies %.3f against %.3f'%(c/tot,four))
