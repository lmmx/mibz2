from ex8 import *
z=open('../best-w1-1.bz2','rb').read(); k=z.find(EMPTY()); a=z[:k]; A=bz2.decompress(a)
which=sys.argv[1:]
if which[0]=="x": pass
else:
 for w,na in (2,2),(4,4),(10,8):
     if str(w) not in which: continue
     for m,pd in ((3,2000000),(4,3000000),(6,3000000)):
         make2(f'h-w{w}-m{m}-{pd}',na,m*na,pd,a,A,aspan=206100)
