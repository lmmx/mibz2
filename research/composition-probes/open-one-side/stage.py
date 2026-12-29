"""Instrument only a disposable archive. Emit little-endian u32 trace records."""
from pathlib import Path
import sys

root = Path(sys.argv[1])
src = root / "src"
path = src / "open/endpoint/out_scratch_flat.rs"
s = path.read_text()
begin = s.index("    fn eliminate<const SPIRALS:")
end = s.index("    /// The elimination without spirals", begin)
loop = s[begin:end].replace("fn eliminate<", "fn record<")
loop = loop.replace("steps: &mut usize)", "steps: &mut usize, events: &mut Vec<u32>)")
join = "let word = self.tape.put(self.word(x), self.word(y));"
assert loop.count(join) == 1
loop = loop.replace(join, """
            let (a,m)=self.tape.get(self.word(x));
            let (b,n)=self.tape.get(self.word(y));
            events.extend([a as u32,m as u32,b as u32,n as u32,aw,bw]);
            """ + join)
s = s[:end] + loop + s[end:]
call = "return unsafe { self.eliminate_narrow_bm8_avx2(remaining, steps) };"
assert s.count(call) == 1
s = s.replace(call, """
                use std::io::Write;
                let mut events = Vec::new();
                let mut arena = self.a.to_vec();
                let mut bytes = self.tape.v.to_vec();
                assert_eq!(self.tape.stop, 256);
                let mut reference = FlatSliceElim::<L>{
                    a: &mut arena, tape: FlatSlice::create(&mut bytes).unwrap(),
                    nodes:self.nodes, avx2:true, _links:std::marker::PhantomData
                };
                let (mut left, mut count) = (*remaining,*steps);
                let start = count;
                reference.record::<false>(&mut left, &mut count, &mut events);
                // Same call and preconditions as shipped, after read-only observation.
                unsafe { self.eliminate_narrow_bm8_avx2(remaining, steps) };
                assert_eq!((*remaining,*steps),(left,count));
                assert_eq!((self.tape.stop,self.tape.failed),
                           (reference.tape.stop,reference.tape.failed));
                let mut live = 0;
                if !self.tape.failed {
                    for side in 0..2 {
                        let mut i = 0;
                        loop {
                            let j = L::next(self.a,i,side);
                            assert_eq!(j,L::next(reference.a,i,side));
                            if j==0 {break}
                            i=j;
                            assert_eq!(self.width(i),reference.width(i));
                            assert_eq!(self.word(i),reference.word(i));
                            let (p,m)=self.tape.get(self.word(i));
                            assert_eq!((p,m),reference.tape.get(reference.word(i)));
                            assert_eq!(&self.tape.v[p..p+m],&reference.tape.v[p..p+m]);
                            live+=1;
                            assert!(live<=2*self.nodes);
                        }
                    }
                }
                let header=[events.len() as u32/6, self.tape.limit as u32,
                    self.tape.stop as u32,self.tape.failed as u32,(count-start) as u32,live];
                let buf: Vec<_>=header.into_iter().chain(events)
                    .flat_map(u32::to_le_bytes).collect();
                std::io::stdout().lock().write_all(&buf).unwrap();
                return;
""")
path.write_text(s)
bins = src / "bin"
bins.mkdir(exist_ok=True)
(bins / "trace.rs").write_text("""
fn main(){
    let args: Vec<_>=std::env::args().collect();
    let data=std::fs::read(&args[1]).unwrap();
    assert_eq!(mibz2::scan(&data).map(Result::unwrap).count(),256);
    let raw=mibz2::decode(&data).unwrap();
    assert_eq!(raw, std::fs::read(&args[2]).unwrap());
}
""")
cut = (root / "examples/cut.rs").read_text()
assert "let spans = &spans[..keep];" in cut
cut = cut.replace("let spans = &spans[..keep];", """
    let skip = a[4].parse::<usize>().unwrap();
    assert!(spans.len()>=skip+keep && keep==256);
    let spans = &spans[skip..skip+keep];""").replace("assert_eq!(start, 32,", "assert!(start >= 32,")
(bins / "slice.rs").write_text(cut)
