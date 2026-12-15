"""Separate exploratory overlay of the bounded pool and production whole::assemble."""
from build import Path,sp,io,tarfile,SOURCE,change
import sys
d=Path(sys.argv[1]).resolve()
d.mkdir(parents=True,exist_ok=True)
pin='da0a91b179c4d715858dc05971758da6fc539fc4'
probe='research/composition-probes/whole-pool-parallel-copy/'
raw=sp.check_output(['git','-C',sp.check_output(['git','rev-parse','--show-toplevel']).strip(),'archive',SOURCE+':src'])
with tarfile.open(fileobj=io.BytesIO(raw)) as t:t.extractall(d/'src',filter='data')
def get(name):return sp.check_output(['git','show',pin+':'+probe+name],text=True)
g={'__file__':str(d/'stage.py'),'__name__':'overlay'}
exec(get('stage.py'),g)
a=d/'src/pooled.rs'
g['rewrite'](a,g['NEW'],g['FACTOR'],'\npub mod parallel_copy;\n')
g['rewrite'](d/'src/stream.rs','const MAX_ITEM: usize =','pub(crate) const MAX_ITEM: usize =')
g['rewrite'](a,'Bits::at(self.data.as_ref(), bit);','parallel_copy::item_bits(self.data.as_ref(), bit);')
(d/'src/pooled/parallel_copy').mkdir(parents=True,exist_ok=True)
(d/'src/pooled/parallel_copy/tests.rs').write_text(get('tests.rs'))
(d/'src/pooled/parallel_copy.rs').write_text(get('parallel_copy.rs')+'''
pub fn force(data:&[u8],workers:usize,copiers:usize)->Vec<u8>{
    let mut shape=whole::Shape::for_input(data.len());
    shape.copiers=copiers;
    assemble(data,workers,candidates(data,workers).expect("candidates"),shape).expect("chain")
}
''')
lib=d/'src/lib.rs'
lib.write_text(lib.read_text()+'''
pub fn shaped(data:&[u8],threads:usize,copiers:usize)->Vec<u8>{
    let mut shape=whole::Shape::for_input(data.len());
    shape.copiers=copiers;
    decode_parallel_shaped(data,threads,shape).unwrap()
}
''')
if 'meter' in sys.argv[2:]:
    from meter import instrument
    instrument(d/'src')
sp.run(['rustc','--edition','2021','-C','target-cpu=native','-C','opt-level=3','-C','codegen-units=1','--cfg','feature="out-scratch-flat"','--crate-name','mibz2','--crate-type','rlib','src/lib.rs'],cwd=d,check=True)
