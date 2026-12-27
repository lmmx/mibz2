from fam import *
import os
def w(n,ss,al=256,l=9):
    f=b''.join(bz2.compress(os.urandom(s) if al==256 else bytes(x%al for x in os.urandom(s)),l) for s in ss); open(f'../f/{n}.bz2','wb').write(f); print(n,len(ss),sum(ss),len(f))
def geo(a,b,g):
    r=[]
    while a<b: r.append(int(a)); a*=g
    return r
w('g-200-1.1',geo(130000,890000,1.1),200)
w('g-200-1.3',geo(130000,890000,1.3),200)
w('g-200-1.5',geo(130000,890000,1.5),200)
w('g-200-2',[130000,445000,890000],200)
w('g-200-2b',[440000,890000],200)
w('g-1',[890000],200)
