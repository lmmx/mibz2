from pathlib import Path
import subprocess,sys
d=Path(__file__).resolve().parent
subprocess.run([sys.executable,str(d.parent/'replication/adapt.py')],check=True)
p=Path('src/open.rs');s=p.read_text()
def patch(u,v):
    global s
    assert s.count(u)==1,(u,s.count(u))
    s=s.replace(u,v)
patch('pub struct Kernel {','pub struct Kernel {\n    packet: packet::Book,')
k='        if QUEUE && !wide && m >= 65_536 && xor {'
patch(k,'''        self.packet.ready = false;
        if QUEUE && !wide && !xor && n>=65_536 && self.lens.len()<=2048 &&
            self.packet.build::<CHUNK,STRIDE>(
            out,&self.spill,heads,&self.bands,&cursors,m as usize,mark){
            stats.table_bytes=8*m as usize;
            return (stats,mark,bits);
        }
'''+k)
k='        let use_lanes = self.predecessor.is_none()'
patch(k,'''        if self.packet.ready{
            self.packet.render(&self.inline16,&self.lens,&self.spelling,n,out);
            return;
        }
'''+k)
p.write_text(s+'\nmod packet;\n')
Path('src/open/packet.rs').write_text((d/'packet.rs').read_text())
p=Path('src/open/outq.rs')
p.write_text(p.read_text()+'\n'+(d/'acquire.rs').read_text())
