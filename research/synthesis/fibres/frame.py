"""Replace only the block body at actual byte boundaries. Verify repack with libbz2."""
import bz2,hashlib,sys
from pathlib import Path
root=Path(sys.argv[1]);w=Path(sys.argv[2])
v=(root/'wiki.bz2').read_bytes()
a=(w/'pivot.bz2').read_bytes()
assert len(a)==len(v)
p=0
d=w/'changed'
d.mkdir(exist_ok=True)
h=hashlib.sha256()
size=0
for i in range(431):
    stem=f'{i:03d}'
    x=(root/'blocks'/(stem+'.coded')).read_bytes()
    j=v.index(x[4:-10],p)
    p=j+len(x)-14
    z=x[:4]+a[j:p]+x[-10:]
    b=bz2.decompress(z)
    h.update(b)
    size+=len(b)
    (d/(stem+'.coded')).write_bytes(z)
    (d/(stem+'.block')).write_bytes(bytes(4)+b)
assert size==209700196
assert h.digest()==hashlib.sha256(bz2.decompress(a)).digest()
print('libbz2',size,h.hexdigest())
