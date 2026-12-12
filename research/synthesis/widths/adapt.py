"""Patch a temporary copy of the ordinary paid construction and tour."""
from pathlib import Path
import subprocess,sys
d=Path(__file__).resolve().parent
subprocess.run([sys.executable,str(d.parent/'replication/adapt.py'),*sys.argv[1:]],check=True)
def change(s,a,b):
    assert s.count(a)==1,(a,s.count(a))
    return s.replace(a,b)
def between(s,a,b,c):
    i=s.index(a)
    return s[:i]+c+s[s.index(b,i):]
p=Path('src/open/endpoint.rs')
s=p.read_text()
s=change(s,'    a: &\'a mut [u32],\n    base:',"    a: &'a mut [u32],\n    tape: Flat<'a>,\n    base:")
s=change(s,'(1 << ID_BITS) | (u32::from(byte) + 1)','atom(byte)')
s=between(s,'        let id = ((self.top - self.base)', '    /// `word` repeated', '''        self.tape.put(left,right,false,false)
    }

''')
s=change(s,'let word = self.join(self.word(x), self.word(y));','let word = self.tape.put(self.word(x),self.word(y),aw<=bw,bw<=aw);')
s=change(s,'            endpoint,\n            bands,','            endpoint,\n            failed,\n            bands,')
s=change(s,'            a: arena,\n            base: 0,','            a: arena,\n            tape:Flat::create(spelling),\n            base: 0,')
s=between(s,'        let room = if SPIRALS', '            let (x, y) = (L::prev', '''        let done = loop {
            if left == 0 {
                break true;
            }
''')
s=between(s,'        while !if spirals {','        stats.steps = steps;', '''        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
''')
s=between(s,'        // After elimination the strip/order prefix','        let mut cursors = [0; 256];','''        begin_inline(if n>=65536{1536}else{0},inline16,lens);
''')
s=between(s,'                if node_word != 0 {','                bands.push(Band::new', '''                let code = e.tape.seal(node_word, a as u8, inline16, lens);
''')
s=change(s,'        assert_eq!(id, 0);\n        cursors','''        assert_eq!(id, 0);
        *failed=e.tape.failed;
        #[cfg(audit)] if n>=65536{
            let q=&e.tape.audit;
            eprintln!("width {n} {ns} {} {} {} {} {} {} {} {} {} {} {} {} {}",
              steps,q.products,q.added,q.ties,q.sum,q.moved,q.used_left,q.used_right,
              q.single,q.amount,q.spans,e.tape.stop,*failed as u8);
        }
        cursors''')
p.write_text(s+'\n'+(d/'arena.rs').read_text())
p=Path('src/open.rs')
s=p.read_text()
s=change(s,'pub struct Kernel {','pub struct Kernel {\n    failed:bool,')
s=change(s,'''        self.spelling.clear();
        if INDUCE && n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }''','''        if !INDUCE { self.spelling.clear(); }''')
s=change(s,'''        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)''','''        if self.failed || !INDUCE || !QUEUE || self.predecessor.is_some() || !self.extra.is_empty()
           || !tour::run(&mut self.edges[..stats.retained],&self.spelling,&self.inline16,&self.lens,
                          n,mark,bits,&mut self.segments,out) {
            out.clear();
            return None;
        }
        Some(stats)''')
s=change(s,'let xor = !lanes::fits(wide, self.lens.len(), m, bits);','let xor = false;')
p.write_text(s)
if 'seams' in sys.argv: sys.exit(0)
p=Path('src/open/tour.rs')
s=change(p.read_text(),'                    pos += x.len();','''                    out[pos+x.len()]=t.slots[i][8];
                    pos += x.len()+1;''')
p.write_text(s)
