"""Separate charges for the shared link call site, without changing the binary."""
import csv,gzip,sys,struct
from pathlib import Path
w=Path(sys.argv[1])
raw=Path(sys.argv[2])
no=set()
for r in csv.DictReader(gzip.open(raw/'displace.csv.gz','rt')):
    if r['arm']=='3' and r['epochs']=='0': no.add(int(r['id']))
assert len(no)==11
print('refused',sorted(no))
data=(w/'train.bin').read_bytes()
i=0
def get(n):
    global i
    x=struct.unpack_from('<'+'I'*n,data,i)
    i+=4*n
    return x
with (w/'retry.bin').open('wb') as f:
    for j in range(117):
        start=i
        n,m,root,strips,bands,bits,codes=get(7)
        i+=4*(512+3*strips+2*m+3*bands)
        for _ in range(codes):
            size=get(1)[0]
            i+=size
        if j in no:f.write(data[start:i])
assert i==len(data)
