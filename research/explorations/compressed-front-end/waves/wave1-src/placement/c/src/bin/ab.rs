use c::*; use c::ooo::*; use cfe_sim::predict::Predictor;
struct K{core:Core,p:Predictor,miss:u64}
impl K{ fn br(&mut self,pc:u64,taken:bool,dep:u64){let d=self.core.uop(dep,None,0,P::Alu); if !self.p.branch(pc,pc+0x80,taken){self.miss+=1;self.core.stall(d+15);} }
 fn u(&mut self,n:usize){for _ in 0..n{self.core.uop(0,None,0,P::Alu);}} }
const QA:u64=0x100_0000; const TA:u64=0x1000_0000; const BA:u64=0x80_0000; const FA:u64=0x90_0000;
// one vector copy of 8 (or fewer) entries, 4 slots
fn mv(kk:&mut K,q:u64,x:usize,o:usize,v:u64){let s=kk.core.uop(0,Some(q+o as u64*2),v,P::Alu);kk.core.uop(s,None,0,P::None);let s=kk.core.uop(s,None,0,P::Alu);kk.core.uop(s,None,v,P::Store);kk.core.touch(TA+(x+o) as u64*4);}
fn exact(kk:&mut K,pc:u64,q:u64,x:usize,span:usize,v:u64){
  kk.br(pc+0x100,span>=8,v);
  if span>=8{let mut i=0;let lim=span-8;loop{kk.br(pc+0x200,i<lim,v);if !(i<lim){break}mv(kk,q,x,i,v);kk.u(1);i+=8}kk.u(1);mv(kk,q,x,lim,v)}
  else{kk.br(pc+0x300,span>=4,v);if span>=4{mv(kk,q,x,0,v);kk.u(1);mv(kk,q,x,span-4,v)}
   else{kk.u(6);for o in 0..3usize{let o=o.min(span-1);let s=kk.core.uop(0,Some(q+o as u64*2),v,P::None);let s=kk.core.uop(s,None,0,P::Alu);kk.core.uop(s,None,v,P::Store);kk.core.touch(TA+(x+o) as u64*4)}}}
}
fn main(){
 let a:Vec<String>=std::env::args().collect(); let d=std::fs::read(&a[1]).unwrap(); let every:usize=a[2].parse().unwrap(); let l3:u64=a[3].parse().unwrap(); let extra:usize=a[4].parse().unwrap(); let pfd:usize=a[5].parse().unwrap();
 let mut t=[[0f64;4];5]; let(mut nb,mut k,mut bn,mut cn,mut ln)=(0.,0,0.,0.,0.);
 for b in cfe::bz::blocks(&d).iter(){ let Some(g)=geo(b) else{continue}; k+=1; if k%every!=0{continue} nb+=1.; let m=g.m;
  let mut za=vec![0u32;m]; let mut cutz=vec![false;m+1]; {let mut cur=[0u32;256];let mut end=[0u32;256];let mut ch=0u32;let mut ep=[usize::MAX;256];
   for j in 0..m{let a=g.lab[j] as usize;let z=g.zofj[j] as usize;if cur[a]==end[a]{cur[a]=ch*1024;end[a]=cur[a]+1008;ch+=1;cutz[z]=true}
    if ep[a]!=j>>16{ep[a]=j>>16;cutz[z]=true} za[z]=cur[a];cur[a]+=1}}
  let mut inv=vec![0u32;m]; for x in 0..m{inv[g.phi[x] as usize]=x as u32}
  let mut by=vec![0u8;m]; {let mut z=0;for a in 0..256{for _ in 0..g.thin[a]{by[z]=a as u8;z+=1}}}
  let mut st=vec![false;m+1]; let mut n=0; for z in 0..m{let x=inv[z] as usize; if z==0||inv[z]!=inv[z-1]+1||g.h[x]!=g.h[inv[z-1] as usize]||by[z]!=by[z-1]{st[z]=true;n+=1}}
  let mut r=0x12345u64;let mut e=0;while e<extra{r^=r<<13;r^=r>>7;r^=r<<17;let z=(r>>20) as usize%m;if !st[z]{st[z]=true;n+=1;e+=1}} st[m]=true;
  bn+=n as f64;
  // now: bands in z order
  let mut bands=vec![];let mut s=0;for z in 1..=m{if st[z]{bands.push((s,z-s,inv[s] as usize));s=z}}
  // now
  {let mut kk=K{core:Core::new(l3),p:Predictor::default(),miss:0};
   for (i,&(z,span,x)) in bands.iter().enumerate(){let i=i as u64;
     let w=kk.core.uop(0,Some(BA+i*8),0,P::None);let mut v=w;for _ in 0..9{v=kk.core.uop(w,None,0,P::Alu)} kk.u(4);
     let mut p=vec![];let mut s=z;for y in z+1..=z+span{if y==z+span||cutz[y]{p.push((s,y-s));s=y}} let cr=p.len()>1||cutz[z]; kk.br(0x1000,cr,v); kk.u(8);
     for (c,&(s,w)) in p.iter().enumerate(){if cr{kk.u(30);kk.br(0x900,c+1<p.len(),v)} exact(&mut kk,if cr{0x5000}else{0x1000},QA+za[s] as u64*2,x+s-z,w,v)}
     kk.u(4);kk.core.uop(0,Some(TA+x as u64*4),v,P::Alu);kk.core.uop(0,Some(TA+(x+span-1) as u64*4),v,P::Alu);kk.u(4);kk.br(0x1400,false,v);}
   let c=&kk.core;t[0][0]+=c.time() as f64;t[0][1]+=kk.miss as f64;t[0][2]+=c.uops as f64;t[0][3]+=c.m2 as f64;}
  // new: A records by x (first piece of each band), fix-up list: tails past U and continuations
  for (md,un) in [(1,16usize),(2,24),(3,32),(4,48)]{
   let mut kk=K{core:Core::new(l3),p:Predictor::default(),miss:0};
   let mut rec=vec![];let mut fix=vec![];
   for &(z,span,x) in &bands{let mut s=z;let mut first=true;for y in z+1..=z+span{if y==z+span||cutz[y]{let w=y-s; if first{rec.push((za[s],x,w));first=false}else{fix.push((za[s],x+s-z,w))} s=y}}}
   rec.sort_by_key(|r|r.1); if md==3{cn+=fix.len() as f64}
   for (i,&(q,x,w)) in rec.iter().enumerate(){let r=BA+i as u64*16; if pfd>0{if let Some(&(q,_,_))=rec.get(i+pfd){kk.core.uop(0,Some(r+pfd as u64*16),0,P::None);kk.core.pf(QA+q as u64*2);}}
     let s=kk.core.uop(0,Some(r),0,P::None);let dx=kk.core.uop(0,Some(r+4),0,P::None);kk.core.uop(0,Some(r+8),0,P::None);let dd=kk.core.uop(dx,None,0,P::Alu);
     let qa=QA+q as u64*2; let mut o=0; while o<un{if x+o<m{mv(&mut kk,qa,x,o,s.max(dd))}else{kk.u(4)} o+=8}
     // branch-free append of the record's index if longer than un
     let sp=kk.core.uop(0,Some(r+12),0,P::Alu);let c=kk.core.uop(sp,None,0,P::Alu);kk.core.uop(c,None,0,P::Alu);kk.core.uop(0,None,0,P::Store);kk.u(2);
     if w>un{fix.push((q+un as u32,x+un,w-un))}}
   if md==3{ln+=fix.len() as f64}
   for (i,&(q,x,w)) in fix.iter().enumerate(){let r=FA+i as u64*16;let v=kk.core.uop(0,Some(r),0,P::None);for f in 1..4{kk.core.uop(0,Some(r+f*4),0,P::None);}kk.u(3);
     // exact with overlap; tails may start before the piece (w<8 tails reach back into A's rows)
     let qa=QA+q as u64*2; if i as f64>=0.&&w<8&&x>=8&&un>0{ /* one vector ending at the piece's end is exact for tails; continuations use the exact writer */ exact(&mut kk,0x3000,qa,x,w,v)}else{exact(&mut kk,0x3000,qa,x,w,v)}
     kk.br(0x3400,i+1<fix.len(),0);}
   let c=&kk.core;t[md][0]+=c.time() as f64;t[md][1]+=kk.miss as f64;t[md][2]+=c.uops as f64;t[md][3]+=c.m2 as f64;}
 }
 println!("l3 {l3} blocks {nb} bands {:.0} cut continuations {:.0} fix-ups(32) {:.0}",bn/nb,cn/nb,ln/nb);
 for (n,r) in ["now","A16+fix","A24+fix","A32+fix","A48+fix"].iter().zip(&t){println!("{n}: {:.0} cycles, {:.0} missed, {:.0} slots, {:.0} L2 load misses",r[0]/nb,r[1]/nb,r[2]/nb,r[3]/nb)}
}
