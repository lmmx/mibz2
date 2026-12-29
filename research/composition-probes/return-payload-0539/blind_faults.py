"""Make bad derivative fixtures only in an isolated temporary directory."""
from pathlib import Path
from tempfile import TemporaryDirectory
import os,shutil,subprocess,sys,struct
w=Path(sys.argv[1]).resolve()
corpus,arm=sys.argv[2:4]
pref=f'{corpus}.{arm}'
pre=pref+'.original'
post=pref+'.edited'
def word(f,at):
    f.seek(at);return struct.unpack('<I',f.read(4))[0]
with (w/pre).open('rb') as file:
    n,m,root,ns,nb,bits,ncodes=[word(file,i*4) for i in range(7)]
    graph=(7+512+3*ns+m+3*nb)*4
    code=word(file,graph)>>bits
    spell=graph+m*4
    for _ in range(code):spell+=4+word(file,spell)
    assert word(file,spell)>0
with (w/post).open('rb') as file:
    edges=20
    code=word(file,20+4*root)>>bits
    at=20+4*m
    for i in range(word(file,16)):
        if i==code: body=at+4
        at+=4+word(file,at)
    assert word(file,at) in (96,96 | 1<<30)
    page=at+12
for name,source,offset,signal in [
    ('root',pre,8,'marked row moved'),('successor',pre,graph,'first return'),
    ('raw-label',pre,spell+4,'unprojected label'),('code',post,page,'page name'),
    ('dictionary',post,body,'edited payload'),('output',corpus+'.ref',0,'block CRC')]:
    with TemporaryDirectory(dir=w) as td:
        dest=Path(td)
        for path in (corpus+'.bz2',corpus+'.ref',pref+'.export.csv',pre,post):
            if path==source:
                shutil.copyfile(w/path,dest/path)
                with (dest/path).open('r+b') as f:
                    f.seek(offset);v=f.read(1)[0];f.seek(offset);f.write(bytes([v^1]))
            else:(dest/path).symlink_to(w/path)
        r=subprocess.run([w/'independent',dest,corpus,arm],capture_output=True,text=True)
        print(name,offset,r.returncode,signal,signal in r.stderr,flush=True)
        assert r.returncode!=0 and signal in r.stderr,r.stderr[:400]
