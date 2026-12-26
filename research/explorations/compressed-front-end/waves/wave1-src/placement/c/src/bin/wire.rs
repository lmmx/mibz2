use c::*; use c::ooo::*; use cfe_sim::predict::Predictor;
struct K{core:Core,p:Predictor,miss:u64}
impl K{ fn br(&mut self,pc:u64,taken:bool,dep:u64){let d=self.core.uop(dep,None,0,P::Alu); if !self.p.branch(pc,pc+0x80,taken){self.miss+=1;self.core.stall(d+15);} } 
 fn u(&mut self,n:usize){for _ in 0..n{self.core.uop(0,None,0,P::Alu);}} }
fn main(){
 let a:Vec<String>=std::env::args().collect(); let d=std::fs::read(&a[1]).unwrap(); let every:usize=a[2].parse().unwrap(); let l3:u64=a[3].parse().unwrap(); let extra:usize=a[4].parse().unwrap();
 let mut t=[[0f64;5];4]; let mut nb=0.; let mut k=0; let mut bn=0.;
 for b in cfe::bz::blocks(&d).iter(){ let Some(g)=geo(b) else{continue}; k+=1; if k%every!=0{continue} nb+=1.;
  let m=g.m;
  let addr=|stride:u32,use_:u32|{let mut za=vec![0u32;m];let mut cur=[0u32;256];let mut end=[0u32;256];let mut ch=0u32;
    for j in 0..m{let a=g.lab[j] as usize;if cur[a]==end[a]{cur[a]=ch*stride;end[a]=cur[a]+use_;ch+=1}za[g.zofj[j] as usize]=cur[a];cur[a]+=1}za};
  let (z0,z1)=(addr(1024,1008),addr(8192,8192));
  let mut inv=vec![0u32;m]; for x in 0..m{inv[g.phi[x] as usize]=x as u32}
  // z bands with extra splits
  let mut st=vec![false;m+1]; let mut n=0usize; let mut by=vec![0u8;m]; {let mut z=0;for a in 0..256{for _ in 0..g.thin[a]{by[z]=a as u8;z+=1}}}
  for z in 0..m{let x=inv[z] as usize; if z==0||inv[z]!=inv[z-1]+1||g.h[x]!=g.h[inv[z-1] as usize]||by[z]!=by[z-1]{st[z]=true;n+=1}}
  let mut r=0x12345u64;let mut e=0;while e<extra{r^=r<<13;r^=r>>7;r^=r<<17;let z=(r>>20) as usize%m;if !st[z]{st[z]=true;n+=1;e+=1}} st[m]=true;
  bn+=n as f64;
  let mut bands=vec![];let mut s=0;for z in 1..=m{if st[z]{bands.push((s,z-s,inv[s] as usize));s=z}}
  let (qa,ta,ba)=(0x100_0000u64,0x1000_0000u64,0x80_0000u64);
  // W0
  for mode in 0..4{
   let mut kk=K{core:Core::new(l3),p:Predictor::default(),miss:0};
   let mut bs=bands.clone(); if mode>=1{bs.sort_by_key(|b|b.2)}
   for (i,&(z,span,x)) in bs.iter().enumerate(){
    let i=i as u64;
    if mode==0{
      let q=qa+z0[z] as u64*2; let w=kk.core.uop(0,Some(ba+i*8),0,P::None); let mut v=w; for _ in 0..9{v=kk.core.uop(w,None,0,P::Alu)} // decode
      kk.u(4); let crossing= z0[z]/1024!=z0[z+span-1]/1024; kk.br(0x1000,crossing,v); if crossing{kk.u(60)} kk.u(8);
      let mv=|kk:&mut K,o:usize,l:usize|{let s=kk.core.uop(0,Some(q+o as u64*2),v,P::Alu);kk.core.uop(s,None,0,P::None);let s=kk.core.uop(s,None,0,P::Alu);let _=l;kk.core.uop(s,None,v,P::Store);kk.core.touch(ta+(x+o) as u64*4);};
      kk.br(0x1100,span>=8,v);
      if span>=8{ let mut i=0; let lim=span-8; loop{ kk.br(0x1200,i<lim,v); if !(i<lim){break} mv(&mut kk,i,8);kk.u(1);i+=8 } kk.u(1);mv(&mut kk,lim,8)}
      else{kk.br(0x1300,span>=4,v); if span>=4{mv(&mut kk,0,4);kk.u(1);mv(&mut kk,span-4,4)}else{kk.u(6);for o in 0..3{let o=o.min(span-1);let s=kk.core.uop(0,Some(q+o as u64*2),v,P::None);let s=kk.core.uop(s,None,0,P::Alu);kk.core.uop(s,None,v,P::Store);kk.core.touch(ta+(x+o) as u64*4)}}}
      kk.u(10); // aa and loop
    } else {
      let q=qa+z1[z] as u64*2; let r=ba+i*12; let s=kk.core.uop(0,Some(r),0,P::None);let sp=kk.core.uop(0,Some(r+4),0,P::None);kk.core.uop(0,Some(r+8),0,P::None);
      let mv=|kk:&mut K,o:usize|{for h in 0..2{let l=kk.core.uop(0,Some(q+(o+8*h) as u64*2),s,P::Alu);kk.core.uop(l,None,0,P::None);let l=kk.core.uop(l,None,0,P::Alu);kk.core.uop(l,None,0,P::Store);if x+o+8*h<m{kk.core.touch(ta+(x+o+8*h) as u64*4)}}};
      let un=if mode==1{16}else if mode==2{32}else{48};
      let mut o=0; while o<un{mv(&mut kk,o);o+=16} kk.u(3);
      loop{let more=o<span; kk.br(0x2000,more,sp); if !more{break} mv(&mut kk,o);kk.u(1);o+=16}
    }
   }
   let c=&kk.core; t[mode][0]+=c.time() as f64;t[mode][1]+=kk.miss as f64;t[mode][2]+=c.uops as f64;t[mode][3]+=c.m2 as f64;
  }}
 println!("blocks {nb} bands {:.0}",bn/nb); for (n,r) in ["now z-order","x-order 16","x-order 32","x-order 48"].iter().zip(&t){println!("{n}: {:.0} cycles, {:.0} missed, {:.0} slots, {:.0} L2 misses of loads",r[0]/nb,r[1]/nb,r[2]/nb,r[3]/nb)}
}
