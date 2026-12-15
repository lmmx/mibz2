"""Screen the largest measured worker stage, including acquisition."""
from pathlib import Path
import sys
here=Path(__file__).parent
exec(compile((here/"budget_patch.py").read_text(),str(here/"budget_patch.py"),"exec"))
f=root/"open/out_tail_tour.rs"
s=f.read_text()
# Duplicate only the two spelling loops for a fixed-extent copy test.
i=s.index("    fn spell_out_u16_v2<")
j=s.index("    // ----",i)
k=s.index("fn spell_evac_u32<",j)
l=s.index("/// The end of phase",k)
a=s[i:j]
b=s[k:l]
def longcopy(t):
    return t.replace("out[d..d + value.len()].copy_from_slice(value);","copy_long(&mut out[d..d+value.len()],value);")
def sized(t):
    t=t.replace("<const FLAT_LONG: bool>","<const FLAT_LONG: bool,const W:usize>").replace("slots: &[[u8; INLINE]],","slots:&[[u8;W]],")
    t=t.replace("spell_out_u16_v2","spell_w").replace("spell_evac_u32","evac_w").replace("::<FLAT_LONG>","::<FLAT_LONG,W>")
    t=t.replace("long_word(&slots[w], long)","long_word((&slots[w][..16]).try_into().unwrap(), long)")
    t=t.replace(" * INLINE"," * W")
    t=t.replace("out[d..d + INLINE].copy_from_slice(&slots[w]);","if d+W<=out.len(){out[d..d+W].copy_from_slice(&slots[w]);}else{let r=n-d;out[d..n].copy_from_slice(&slots[w][..r]);}")
    return t
extra="""
#[inline(always)]
fn copy_long(dst:&mut [u8],src:&[u8]){
    let l=src.len();
    if (17..=32).contains(&l){
        dst[..16].copy_from_slice(&src[..16]);
        dst[l-16..].copy_from_slice(&src[l-16..]);
    }else if (33..=64).contains(&l){
        dst[..32].copy_from_slice(&src[..32]);
        dst[l-32..].copy_from_slice(&src[l-32..]);
    }else{dst.copy_from_slice(src)}
}
fn expand<const W:usize>(slots:&[[u8;16]],widths:&[u8],long:&[u8])->(Vec<[u8;W]>,Vec<u8>){
    let mut wide=vec![[0u8;W];slots.len()];
    let mut counts=widths.to_vec();
    for(i,slot)in slots.iter().enumerate(){
        if counts[i]==LONG{
            let s=long_word(slot,long);
            if s.len()<=W{
                counts[i]=s.len()as u8;
                wide[i][..s.len()].copy_from_slice(s);
                continue
            }
        }
        wide[i][..16].copy_from_slice(slot);
    }
    (wide,counts)
}
"""
body=longcopy(a).replace("spell_out_u16_v2","spell_fixed").replace("spell_evac_u32","evac_fixed")
s=s[:j]+"\n"+body+sized(a)+s[j:]+"\n"+longcopy(b).replace("spell_evac_u32","evac_fixed")+sized(b)+extra
i=s.index("self.spell_out_u16_v2::<FLAT_LONG>")
j=s.index(";",i)
call=s[i:j]
wide=""
for m,w in [(3,32),(4,64)]:
    other=call.replace("spell_out_u16_v2::<FLAT_LONG>",f"spell_w::<FLAT_LONG,{w}>").replace("slots,","&u,").replace("widths,","&v,")
    wide+=f"{m}=>{{let (u,v)=expand::<{w}>(slots,widths,long);"+other+"},"
s=s[:i]+"match crate::tap::mode(){2=>"+call.replace("spell_out_u16_v2","spell_fixed")+","+wide+"_=>"+call+"}"+s[j:]
f.write_text(s)

