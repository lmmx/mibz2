use c::*; use c::ooo::*;
fn main(){
 let a:Vec<String>=std::env::args().collect(); let d=std::fs::read(&a[1]).unwrap(); let every:usize=a[2].parse().unwrap(); let l3:u64=a[3].parse().unwrap(); let nl:usize=a[4].parse().unwrap(); let extra:usize=a.get(5).map_or(918,|x|x.parse().unwrap());
 let mut tot=[0f64;12]; let mut nb=0; let mut k=0;
 for b in cfe::bz::blocks(&d).iter(){ let Some(g)=geo(b) else{continue}; k+=1; if k%every!=0{continue} nb+=1;
  let m=g.m;
  // chunked z address: byte's queue in chunks 1008/1024 allocated in L order
  let mut za=vec![0u32;m]; {let mut cur=[0u32;256];let mut end=[0u32;256];let mut ch=0u32;let mut ep=0;
    for j in 0..m{ let a=g.lab[j] as usize; if j>>16!=ep{ep=j>>16;cur=[0;256];end=[0;256]} if cur[a]==end[a]{cur[a]=ch*1024;end[a]=cur[a]+1008;ch+=1} za[g.zofj[j] as usize]=cur[a];cur[a]+=1} tot[8]+=ch as f64;}
  // x bands
  let mut starts=vec![false;m+1]; let mut nbnd=0; for x in 0..m{ if x==0||g.phi[x]!=g.phi[x-1]+1||g.h[x]!=g.h[x-1]||za[g.phi[x] as usize]!=za[g.phi[x-1] as usize]+1{starts[x]=true;nbnd+=1}}
  let mut r=0x12345u64; let mut e=0; while e<extra{r^=r<<13;r^=r>>7;r^=r<<17;let x=(r>>20) as usize%m;if !starts[x]{starts[x]=true;nbnd+=1;e+=1}}
  let mut band=vec![0u32;m]; let mut c=0u32; for x in 0..m{if starts[x]&&x>0{c+=1} band[x]=c}
  tot[7]+=nbnd as f64;
  let next=|x:usize|g.jofz[g.phi[x] as usize] as usize;
  // segments: 96 anchors; follow with lanes
  let nseg=96; let at:Vec<usize>=(0..nseg).map(|i|(g.mark as usize+i*m/nseg)%m).collect(); let mut isa=vec![false;m]; for &a in &at{isa[a]=true}
  for mode in 0..2{
   let lanes=if mode==0{12}else{nl};
   let mut core=Core::new(l3);
   let (t0,tb,tc,tr,te,tp,ts)=(0x10_0000u64,0x100_0000u64,0x110_0000u64,0x120_0000u64,0x200_0000u64,0x400_0000u64,0x500_0000u64);
   // warm: tables recently built (mode1), table recently written (mode0): last 256KB
   if mode==0{for l in 0..(m as u64*4/64){core.touch(t0+l*64)}} else {for l in 0..(m as u64*2*1024/1008/64){core.touch(te+l*64)} for l in 0..(m as u64/8/64+1){core.touch(tb+l*64)} for l in 0..(m as u64/16/64+1){core.touch(tc+l*64)} for l in 0..(nbnd as u64*8/64+1){core.touch(tr+l*64)}}
   let mut st:Vec<(usize,bool)>=at[..lanes].iter().map(|&a|(a,false)).collect(); let mut nx=lanes; let mut rdy=vec![0u64;lanes]; let mut live=lanes; let mut cnt=0usize; let mut page=0u64; let mut done=vec![false;lanes];
   while live>0{
    let mut fin=vec![false;lanes];
    for step in 0..32u64{ for l in 0..lanes{ let x=st[l].0; let dep=rdy[l];
      let idle=done[l]||fin[l];
      if !idle{cnt+=1}
      let bt=ts+l as u64*64+step*2;
      if mode==0{ // state = links entry; x is current row whose link is loaded
        let mv=core.uop(dep,None,0,P::None); let sh=core.uop(mv,None,0,P::Shift); core.uop(sh,None,0,P::Store); let an=core.uop(dep,None,0,P::Alu);
        rdy[l]=core.uop(0,Some(t0+x as u64*4),an,P::None);
      } else {
        let t=core.uop(dep,None,0,P::Shift); 
        let ld=core.uop(0,Some(tb+(x as u64>>6)*8),t,P::None); let u=core.uop(ld.max(dep),None,0,P::Shift); let pc=core.uop(u,None,0,P::Pop);
        let u=core.uop(pc,Some(tc+(x as u64>>6)*4),t,P::Alu);
        let bn=band[x] as u64;
        let z=core.uop(dep,Some(tr+bn*8),u,P::Alu); let ce=core.uop(0,Some(tr+bn*8+4),u,P::None); core.uop(ce,None,0,P::Store);
        let v=core.uop(ce,Some(te+za[g.phi[x] as usize] as u64*2),z,P::Alu); rdy[l]=core.uop(v,None,0,P::None);
      }
      let _=bt;
      if !idle{let y=next(x); st[l].0=y; if isa[y]{fin[l]=true}}
    }}
    // flush: 50 slots a lane: 2 loads 2 stores and bookkeeping
    for l in 0..lanes{ for q in 0..46{core.uop(0,None,0,if q%4==0{P::Store}else{P::Alu});} core.touch(tp+page*64);core.touch(tp+page*64+32);page+=1;
      if fin[l]{ // mispredict
        let t=core.time();core.stall(t+18); if nx<nseg{st[l].0=at[nx];nx+=1;}else{done[l]=true;live-=1}}}
   }
   assert_eq!(cnt,m);
   let o=mode*3; tot[o]+=core.time() as f64; tot[o+1]+=core.m2 as f64/m as f64; tot[o+2]+=core.uops as f64/m as f64; if mode==1{tot[6]+=core.m1 as f64/m as f64}else{tot[9]+=core.m1 as f64/m as f64}
   tot[10]+=if mode==0{m as f64}else{0.};
  }
 }
 let n=nb as f64; println!("blocks {nb} m {:.0} bands {:.0} chunks {:.0}",tot[10]/n,tot[7]/n,tot[8]/n);
 println!("now : {:.0} cycles, {:.2}/hop, L1m {:.2} L2m {:.2} a hop, slots {:.1}",tot[0]/n,tot[0]/tot[10],tot[9]/n,tot[1]/n,tot[2]/n);
 println!("new : {:.0} cycles, {:.2}/hop, L1m {:.2} L2m {:.2} a hop, slots {:.1}",tot[3]/n,tot[3]/tot[10],tot[6]/n,tot[4]/n,tot[5]/n);
}
