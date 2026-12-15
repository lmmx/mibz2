"""Compare the changed owned decoder and raw inverse against the pinned source."""
import sys, subprocess as sp
from pathlib import Path
d=Path(sys.argv[1]).resolve()
s=sp.check_output(['git','show','b3770017298f3418def43242cd04c4d6223c5206:src/lib.rs'],text=True)
i=s.index('pub(crate) fn decode_owned<')
stock=s[i:s.index('\n}',i)+2].replace('fn decode_owned<','fn control_owned<')
lib=d/'src/lib.rs'
saved=lib.read_text()
try:
    lib.write_text(saved+'\n'+stock+'\nmod differential {\n'+Path('differential.rs').read_text()+'\n}\nfn main(){differential::check()}\n')
    sp.run(['rustc','--edition','2021','-C','target-cpu=native','-C','opt-level=2','-C','debug-assertions=yes','-C','overflow-checks=yes','--cfg','feature="out-scratch-flat"','--crate-name','mibz2','src/lib.rs','-o','checks'],cwd=d,check=True)
    sp.run([d/'checks'],cwd=d,check=True)
finally:
    lib.write_text(saved)
