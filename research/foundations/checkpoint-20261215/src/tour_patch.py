"""Independent fast candidate with phase breakdown and folded downstream tests."""
from pathlib import Path
import sys, subprocess
here=Path(__file__).parent
root=Path(sys.argv[1])/"src"
subprocess.run(["patch","--batch","-p1","-d",str(root.parent)],stdin=open("results/fast.patch"),check=True)
s0=(here/"split_patch.py").read_text()
exec(s0[:s0.index('f=root/"open/endpoint')])
f=root/"open/endpoint/out_scratch_flat.rs"
s=f.read_text()
s=once(s,"let ordered = L::STRIDE","let ordered = crate::tap::mode()!=0 && L::STRIDE")
i=s.index("    fn induced_out_scratch_flat_with<")
j=s.index("\n}\n\nstruct FlatSliceElim",i)
p=s[i:j]
p=before(p,"let tape = FlatSlice::create",start())
p=before(p,"if spirals {",next_tick(0))
p=before(p,"e.assign_bottom(",next_tick(1))
p=before(p,"const LONG_TABLE:",next_tick(2))
p=before(p,"Some(cursors)",tick(3)+"crate::tap::inc(10,1); crate::tap::inc(11,stats.steps as u64);")
f.write_text(s[:i]+p+s[j:])
exec(s0[s0.index('f=root/"open.rs"'):].replace('p=before(p,"let First {",start())','').replace('p=before(p,"let mut cursors = if INDUCE {",tick(4))','').replace('p=before(p,"stats.bands = self.bands.len();",start())','').replace("p+tick(5)+s[j:]","p+s[j:]"))
f=root/"open/out_tail_tour.rs"
s=f.read_text()
s=once(s,'let phase1 = self.run_out_u16_v2(',start()+'let phase1 = self.run_out_u16_v2(')
s=before(s,"let ok = self.spell_out_u16_v2",next_tick(4))
s=before(s,"if !ok {",tick(5))
s=once(s,"fn run_out_u16_v2(","fn run_out_u16_v2<const K:usize,const D:u32>(")
k=s.index("    fn run_out_u16_v2<")
j=s.index("    #[cold]",k)
body=s[k:j].replace("LANES","K")
body=once(body,'let mask = (1 << bits) - 1;', 'let bits=if D==0{bits}else{D}; let mask = (1 << bits)-1;')
s=s[:k]+body+s[j:]
i=s.index("self.run_out_u16_v2(")
j=s.index(";",i)
call=s[i:j]
def chase(k,d=0):
    return call.replace("run_out_u16_v2(",f"run_out_u16_v2::<{k},{d}>(")
m="match crate::tap::mode(){2=>"+chase(6)+",3=>"+chase(10)+",4=>"+chase(12)+",5=>"+chase(16)+",6 if bits==17=>"+chase(8,17)+",6 if bits==18=>"+chase(8,18)+",_=>"+chase(8)+"}"
s=s[:i]+m+s[j:]
# In the common case of a pair of inline codes, write them together.
# The original hoisted page margin covers these two writes.
startp=s.index("                for (wi, &word) in cur_buf[..cnt].iter().enumerate() {")
stopp=s.index("                p = next_p;",startp)
loop=s[startp:stopp]
loop=once(loop,"for (wi, &word) in cur_buf[..cnt].iter().enumerate() {","""let mut wi=0;
    while wi<cnt {
        let word=cur_buf[wi];
        if PAIR&&wi+1<cnt{
            let a=word as usize;
            let b=cur_buf[wi+1]as usize;
            let (x,y)=(widths[a],widths[b]);
            if x<=16&&y<=16{
                let p=d+x as usize;
                out[d..d+16].copy_from_slice(&slots[a]);
                out[p..p+16].copy_from_slice(&slots[b]);
                d=p+y as usize;
                wi+=2;
                continue
            }
        }
""")
loop=loop.rstrip()[:-1]+"wi+=1; }\n"
s=s[:startp]+loop+s[stopp:]
s=once(s,"fn spell_out_u16_v2<const FLAT_LONG: bool>","fn spell_out_u16_v2<const FLAT_LONG: bool,const PAIR:bool>")
i=s.index("self.spell_out_u16_v2::<FLAT_LONG>")
j=s.index(";",i)
call=s[i:j]
s=s[:i]+"if crate::tap::mode()==7{"+call.replace("FLAT_LONG>","FLAT_LONG,true>")+"}else{"+call.replace("FLAT_LONG>","FLAT_LONG,false>")+"}"+s[j:]
f.write_text(s)

