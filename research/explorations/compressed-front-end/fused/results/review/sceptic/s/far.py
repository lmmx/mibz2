from mem4 import *
d=phrases(300_000,3,60,5000,1); wk=open('/home/user/mibz2/corpora/wikidata.bz2','rb').read()[:0]
tail=open('/home/user/mibz2/target/cfe-fused/mem/jb/in/mixed-3.bz2','rb').read()+open(F+'best1.bz2','rb').read()+open(F+'handoff.bz2','rb').read()
with open(F+'far.bz2','wb') as f:
    f.write(open('/home/user/mibz2/target/cfe-fused/mem/jb/in/text-1.bz2','rb').read())
    n=(1<<29)//14
    # so that the bit 2^32 lies in the first blocks behind them
    for _ in range(n//100000): f.write(e*100000)
    f.write(e*(n%100000-7000)); f.write(tail)
import os; print(os.path.getsize(F+'far.bz2')*8/2**32)
