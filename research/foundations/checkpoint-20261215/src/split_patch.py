"""Research-only overlay. One binary, named stages, fixed methods, checked outputs."""
import sys
from pathlib import Path

root=Path(sys.argv[1])/"src"
here=Path(__file__).parent


def once(s,left,right):
    assert s.count(left)==1,(left,s.count(left))
    return s.replace(left,right)


def before(s,a,x):
    return once(s,a,x+a)


def start():
    return "let begin=std::time::Instant::now();\n"


def tick(num):
    return f"crate::tap::tick({num},begin);"


def next_tick(num):
    return tick(num)+start()


def insert_extra():
    return []


f=root/"open/endpoint/out_scratch_flat.rs"
s=f.read_text()
l=s.index("    fn induced_out_scratch_flat_with<L: Links>")
r=s.index("\n}\n\nstruct FlatSliceElim",l)
m=s[l:r]
a=m.index("        let mut e = FlatSliceElim::<L>")
b=m.index("        // "+chr(96)+"hdr"+chr(96),a)
prefix=before(m[:a],"let tape = FlatSlice::create",start())
suffix=before(m[b:],"Some(cursors)",tick(3))
stock=before(m[a:b],"if spirals {",next_tick(0))
stock=before(stock,"e.assign_bottom(",next_tick(1))
stock+=next_tick(2)
stock=prefix+stock+suffix
prologue=prefix.replace("induced_out_scratch_flat_with<L: Links>", "induced_v<const M:u8,const SKIP:bool>")
prologue+="""
        if most>65533{return None}
        let mut tape=tape;
        let (raw,rest)=arena.split_at_mut(4*(most+1));
        let (a,_) = raw.as_chunks_mut::<4>();
        let (x,y,h,t)=if M==0||M==3{hole_form(strips_raw,image_order,n,a,rest)?}
                            else{passive_form(strips_raw,image_order,n,a,rest)?};
        stats.spirals=false;
        stats.open_nodes=t;
"""
choices=[
    "self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)"]
for kind,skip in [(3,False),(0,False),(0,True),(1,False),(1,True),(2,False),(2,True)]:
    choices.append(f"self.induced_v::<{kind},{str(skip).lower()}>(ns, n, thin, stats, most, scratch_out)")
def specials():
    return []
code,guards,extra=specials() or ("","","")
prologue+=next_tick(0)+"""
        let (x,y,h)=if M==3{hole_reduce(a,x,y,h,n,&mut tape,&mut stats.steps)?}
             """+guards+"""else{variant::<M,SKIP>(a,x,y,h,n,&mut tape,&mut stats.steps)?};
        """+next_tick(1)+"""
        let head=if M==0||M==3{hole_release(a,x,y,h,stats.retained as u32)}
                      else{passive_release::<M>(a,x,y,h,stats.retained as u32)}as u32;
        let live_nodes_words=4*(t+1);
        """+next_tick(2)
new=(prologue+suffix).replace("L::","Narrow::")
new=once(new,"let mut id = Narrow::next(live, 0, 0);","let mut id = head;")
s=s[:l]+stock+"\n\n"+new+s[r:]
s+="\n"+(here/"hole.rs").read_text()+(here/"bridge.rs").read_text()+code
call=choices[0]
dispatch=''.join(f'{i} => {fun},\n' for i,fun in enumerate(choices))
verify=''.join(f'{i} => {fun.replace("self.","other.").replace("stats, most, scratch_out","&mut info, most, &mut v")},\n' for i,fun in enumerate(choices))
s=once(s,call,"""
        let mode=crate::tap::mode();
        let ans=if mode==99{
            let backup=self.edges[..4*ns].to_vec();
            let res="""+call+""";
            for trial in 1.."""+str(len(choices))+"""{
                let mut other=Kernel::default();
                other.edges.resize(self.edges.len(),0x5555aaaa);
                other.edges[..4*ns].copy_from_slice(&backup);
                let mut info=*stats;
                let mut v=vec![0;scratch_out.len()];
                let candidate=match trial {"""+verify+"""_=>unreachable!()};
                assert!(candidate.is_some());
                assert_eq!(candidate,res);
                assert_eq!(stats.open_nodes,info.open_nodes);
                assert_eq!(stats.steps,info.steps);
                assert_eq!(self.bands.len(),other.bands.len());
                for (a,b) in self.bands.iter().zip(&other.bands){assert_eq!(a.0,b.0)}
                assert_eq!(self.lens,other.lens);
                assert_eq!(self.inline16,other.inline16);
                assert_eq!(self.spelling,other.spelling);
            }
            res
        }else{
            match mode{"""+dispatch+"""_=>unreachable!()}
        };
        assert!(ans.is_some());
        crate::tap::inc(10,1);
        crate::tap::inc(11,stats.steps as u64);
        ans
""")
f.write_text(s)

f=root/"open.rs"
s=f.read_text()
i=s.index("    fn finish_with<")
j=s.index("        (stats, mark, bits)",i)
p=s[i:j]
p=before(p,"let First {",start())
p=before(p,"let mut cursors = if INDUCE {",tick(4))
p=before(p,"stats.bands = self.bands.len();",start())
s=s[:i]+p+tick(5)+s[j:]
s=once(s,"    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {","""
    fn walk(&mut self,n:usize,m:usize,mark:u32,bits:u32,out:&mut Vec<u8>){
        let begin=std::time::Instant::now();
        self.walk_raw(n,m,mark,bits,out);
        crate::tap::tick(6,begin);
        crate::tap::inc(12,1);
    }
    fn walk_raw(&mut self,n:usize,m:usize,mark:u32,bits:u32,out:&mut Vec<u8>){
""")
f.write_text(s)
f=root/"pooled.rs"
s=f.read_text()
i=s.index("let mut br = Bits::at(self.data.as_ref(), bit);")
j=s.index("bytes.ok().map(|bytes| Done",i)
p=s[i:j]
p=before(p,"let mut br = Bits",start())
p=before(p,"let bytes = decode_owned(",next_tick(7))
s=s[:i]+p+tick(8)+"crate::tap::inc(13,1);"+s[j:]
f.write_text(s)
f=root/"lib.rs"
with f.open("a") as lib:
    lib.write("""
pub mod tap{
use std::sync::atomic::{AtomicU64,Ordering::Relaxed};
static T:[AtomicU64;16]=[const{AtomicU64::new(0)};16];
static MODE:AtomicU64=AtomicU64::new(0);
pub fn mode()->u64{MODE.load(Relaxed)}
pub fn begin(m:u64){MODE.store(m,Relaxed); for t in &T{t.store(0,Relaxed);}}
pub fn inc(i:usize,v:u64){T[i].fetch_add(v,Relaxed);}
pub fn tick(i:usize,at:std::time::Instant){inc(i,at.elapsed().as_nanos() as u64)}
pub fn get()->[u64;16]{std::array::from_fn(|i|T[i].load(Relaxed))}
}
""")

