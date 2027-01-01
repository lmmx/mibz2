"""Use the main paired runner, interleaving two file orders within each cell."""
from pathlib import Path
s=Path(__file__).with_name('screen.py').read_text()
s=s[:s.index('def cells():')]+'''def cells():
    yield ['c06','c07'],0,arms,8,4,0
'''+s[s.index('def run('):]
s=s.replace('proc,rows=run(names,w,m,l,n,cap)','proc,rows=run(names[::1 if i%2==0 else -1],w,m,l,n,cap)')
s=s.replace('name=names[int(row[0])%len(names)]','name=names[(int(row[0])+i)%len(names)]')
exec(compile(s,'screen.py','exec'))
