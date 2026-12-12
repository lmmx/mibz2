"""Apply only in an archive. The reader with smaller epochs serves as a control."""
from pathlib import Path
import subprocess,sys
d=Path(__file__).resolve().parent
subprocess.run([sys.executable,str(d.parent/'replication/adapt.py')],check=True)
if 'control' in sys.argv:sys.exit()
def patch(a,b,n=1):
    global s
    assert s.count(a)==n,(a,s.count(a))
    s=s.replace(a,b)
p=Path('src/open/outq.rs')
s=p.read_text()
patch('EPOCH: u32 = 1 << 16;', 'EPOCH: u32 = 1 << 12;')
patch('(st.epoch as usize) << 16','(st.epoch as usize) << 12',2)
patch('st.epoch << 16','st.epoch << 12',4)
patch('mark_epoch: mark >> 16','mark_epoch: mark >> 12')
patch('mark_lo: (mark & 0xFFFF)','mark_lo: (mark & 0xFFF)')
if 'epoch' not in sys.argv:s+='\n'+(d/'reader.rs').read_text()
p.write_text(s)
p=Path('src/open.rs')
s=p.read_text()
patch('outq::write_iota16(&mut out[cur..cur + 32], m as u16);','outq::write_iota16(&mut out[cur..cur + 32], (m&4095) as u16);')
patch('(self.pass.f.m & 0xFFFF) + (runs.len() as u32) * LIMIT < (1 << 16)','(self.pass.f.m & 0xFFF) + (runs.len() as u32) * LIMIT < (1 << 12)')
if 'epoch' in sys.argv:
    p.write_text(s)
    sys.exit()
patch('pub struct Kernel {','pub struct Kernel {\n    pairs:pairs::Pairs,')
key='        let xor = !lanes::fits(wide, self.lens.len(), m, bits);'
patch(key,key+'''
        self.pairs.ready=false;
        if QUEUE && INDUCE && !xor && n>=65536 && self.lens.len()<=65536 &&
            self.pairs.build::<CHUNK,STRIDE>(m as usize,mark as usize,&self.bands,
                 &cursors,out,&self.spill,heads){
            self.pairs.ready=true;
            #[cfg(confirm)]{
                wire_fwd_edges::<CHUNK,STRIDE>(out,&self.spill,heads,&self.bands,&cursors,
                    bits,wide,&mut self.edges,&mut self.extra);
                self.pairs.compare(m as usize,&self.edges,bits);
            }
            return (stats,mark,bits);
        }
''')
key='        if use_lanes && tour::run('
patch(key,'''        if self.pairs.ready {
            self.pairs.spell(out,n,&self.inline16,&self.lens,&self.spelling);
            return;
        }
'''+key)
p.write_text(s+'\nmod pairs;\n')
Path('src/open/pairs.rs').write_text((d/'pairs.rs').read_text())
