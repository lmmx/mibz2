from pathlib import Path
import subprocess,sys
d=Path(__file__).resolve().parent
if 'stock' not in sys.argv:subprocess.run([sys.executable,str(d.parent/'replication/adapt.py')],check=True)
if 'trial' not in sys.argv:sys.exit(0)
def change(a,b):
    global s
    assert s.count(a)==1,a
    s=s.replace(a,b)
def sub(mod,name,body,scope='pub(crate) '):
    p=Path('src')/mod
    p.mkdir(exist_ok=True)
    (p/(name+'.rs')).write_text(body)
    r=p.with_suffix('.rs')
    r.write_text(r.read_text()+f'\n{scope}mod {name};\n')
sub('huff','words',(d/'words.rs').read_text())
sub('runs','words',(d/'front.rs').read_text())
sub('open','passage',(d/'passage.rs').read_text(),'')
sub('pooled','early',(d/'pool.rs').read_text(),'')
p=Path('src/block.rs');s=p.read_text()
i=s.index('pub fn read_item_with_scratch(')
s=s[i:s.index('    if syms.capacity() < MAX_SYMS {',i)]
change('pub fn read_item_with_scratch(', 'pub(crate) fn read_plan(')
change('    scratch: &mut ScanScratch,','''    scratch: &mut ScanScratch,
    banks: &mut crate::huff::words::Banks,
    tape: &mut crate::runs::words::Tape,''')
change('    // the selectors, move-to-front coded, as coalesced runs;', '''    if !(512..=5000).contains(&n_sel) || n_in_use>128 {fail!(ErrorKind::BadSelectors);}
    // the selectors, move-to-front coded, as coalesced runs;''')
a='scratch.tables[g].build_into(&lens[..alpha], build_pairs, build_triples);'
change(a,a+'\n            banks.prepare(g,&scratch.tables[g]);')
s+='''    if let Err(k)=banks.read(&scratch.tables,&scratch.runs[..n_runs],&mut r,data,n_sel*GROUP,tape){fail!(k);}
    br.set(r);
    Ok(Item::Block(Symbols{crc,orig_ptr,seq_to_unseq,syms,eob,max_len}))
}
'''
p.write_text(p.read_text()+'\n'+s)
p=Path('src/runs.rs');s=p.read_text()
change('fn front_fast(k: Kernels)', 'pub(crate) fn front_fast(k: Kernels)')
change('pub struct Runs {','pub struct Runs {\n    pub(crate) words: words::Tape,')
change('            runs: Vec::new(),','            runs: Vec::new(),\n            words: words::Tape::default(),')
key='    // ---- Pass 1: 64-symbol'
change(key,'''    if std::mem::take(&mut f.words.active) {
        return Some(f.words.apply(b));
    }
'''+key)
p.write_text(s)
p=Path('src/pooled.rs');s=p.read_text()
k='        let mut syms: Vec<u16> = Vec::new();'
change(k,k+'\n        let mut banks=crate::huff::words::Banks::new();')
k='                let mut br = Bits::at(self.data, bit);'
change(k,'''                if let Some(v)=early::early(self.data,bit,level,&mut scratch,k,&mut scan,&mut banks,&mut out,worker){
                    return Some(v);
                }
'''+k)
p.write_text(s)
