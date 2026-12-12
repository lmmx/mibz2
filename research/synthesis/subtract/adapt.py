from pathlib import Path
import subprocess,sys
d=Path(__file__).resolve().parent
subprocess.run([sys.executable,str(d.parent/'replication/adapt.py')],check=True)
p=Path('src/open.rs')
s=p.read_text()
def patch(a,b):
    global s
    assert s.count(a)==1,(a,s.count(a))
    s=s.replace(a,b)
patch('pub struct Kernel {','pub struct Kernel {\n    joined: join::Dictionary,')
patch('        if QUEUE && !wide && m >= 65_536 && xor {','''        self.joined.active=false;
        if QUEUE && !wide && !xor && n>=65536 && m>=512*96 && bits<=18 && self.lens.len()<=1792 {
            self.joined.init(&self.inline16,&self.lens);
            join::wire::<CHUNK,STRIDE>(
                out,&self.spill,heads,&self.bands,&cursors,bits,&mut self.edges[..m as usize],mark);
        } else if QUEUE && !wide && m >= 65_536 && xor {''')
patch('''        if use_lanes && tour::run(''','''        if self.joined.active {
            self.joined.active=false;
            if !tour::run(&mut self.edges[..m],&self.spelling,&self.joined.slots,&self.joined.lens,
                n,mark,bits,&mut self.segments,out,true) {
                #[cfg(audit)] eprintln!("serial {}",n);
                emit(&self.edges[..m],&[],&self.spelling,&self.joined.slots,&self.joined.lens,n,mark,bits,out);
            }
            return;
        }
        if use_lanes && tour::run(''')
patch('n,mark,bits,&mut self.segments,out) {','n,mark,bits,&mut self.segments,out,false) {')
p.write_text(s+'\nmod join;\n')
Path('src/open/join.rs').write_text((d/'join.rs').read_text())
p=Path('src/open/tour.rs')
s=p.read_text()
patch('    pub fn build(&mut self, s: &mut Supply)', '    fn build(&mut self, s: &mut Supply, split:bool)')
patch('        let p: [usize; A] = std::array::from_fn(|i| (mark + i * m / A) % m);','''        const W:usize=super::join::STEP;
        let residue=mark%W;
        debug_assert!(!split || (t.lens.len()==super::join::LEN && m>=W*A && bits<=18));
        let (step,base) = if split {(W,residue)}else{(1,0)};
        let count=(m-base).div_ceil(step);
        let off=mark/step;
        let p: [usize; A] = std::array::from_fn(|i| base+((off+i*count/A)%count)*step);''')
patch('                    let j = (((x + m - mark) % m) * A).div_ceil(m);','''                    let j = (((x/step + count - off) % count) * A).div_ceil(count);''')
patch('        if total != m || left != 0 {','''        if (!split && total!=m) || total>m || left!=0 {''')
patch('        self.count = A;', '''        #[cfg(audit)]
        if split{eprintln!("deliver {} {} {}",m,mark,total);}
        self.count = A;''')
patch('segments:&mut Segments,out:&mut Vec<u8>', 'segments:&mut Segments,out:&mut Vec<u8>,split:bool')
patch('segments.build(&mut s)','segments.build(&mut s,split)')
p.write_text(s)
