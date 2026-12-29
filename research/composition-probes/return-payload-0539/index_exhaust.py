import sys,subprocess,shutil
from pathlib import Path
d=Path(__file__).resolve().parent
w=Path(sys.argv[1])
arm=sys.argv[2]
s=w/('src-'+arm+'-direct')/'src/open/endpoint/out_scratch_flat'
f=s.with_suffix('.rs').read_text()
a=f.index('const FLAT_SPACE')
b=f.index('fn begin_inline_reset',a)
h=w/('exhaust-'+arm)
h.mkdir(exist_ok=True)
shutil.copy(s/'indexed.rs',h/'indexed.rs')
(h/'main.rs').write_text('#![forbid(unsafe_code)]\nmod indexed;\nconst INLINE:usize=16;\n'+f[a:b].split('#[inline]\nfn begin_inline_reset')[0].rstrip().removesuffix('#[inline(always)]').removesuffix('#[inline]')+'\n'+(d/'index_exhaust.rs').read_text())
subprocess.run(['rustc','--edition=2021','-O','-Adead_code',h/'main.rs','-o',h/'test'],check=True)
subprocess.run([h/'test'],check=True)
