#![allow(dead_code)]
mod bits; mod block; mod huff;
use std::{cell::Cell,sync::atomic::{AtomicBool,Ordering::Relaxed},time::Instant};
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum ErrorKind{NoSymbols,BadBlockMagic,Randomised,BadOrigPtr,BadGroups,BadSelectors,BadSelector,BadCodeLength,BadHuffmanCode,SelectorOverrun,Truncated}
pub static K1:AtomicBool=AtomicBool::new(false);
thread_local!{pub static RUNS:Cell<(u32,u32)>=Cell::new((0,0));}
fn set(arm:&str){ // A | A1 | S | S1 | T<2|3>:tail:look:step:miss
  let v:Vec<_>=arm.split(':').collect(); let g=|i:usize|v[i].parse::<u64>().unwrap();
  let (p,k,n3)=match v[0]{"A"=>(0,false,false),"A1"=>(0,true,false),"S"=>(1u64<<62,false,false),"S1"=>(1<<62,true,false),
    t=>{let n=if t=="T3"{3}else{2};((2u64<<62)|n<<48|g(4)<<36|g(3)<<24|g(2)<<12|g(1),true,n==3)}};
  huff::POLICY.store(p,Relaxed);K1.store(k,Relaxed);N3.store(n3,Relaxed);}
pub static N3:AtomicBool=AtomicBool::new(false);
type Out=(Vec<u8>,Vec<u32>,u32,Option<ErrorKind>,u64,bool);
fn one(d:&[u8],bit:u64,sc:&mut block::ScanScratch)->Out{
  let mut br=bits::Bits::at(d,bit);
  match block::read_item_compact_with_scratch(&mut br,9,Default::default(),sc){
   Ok((block::CompactItem::Block(s),_))=>(s.syms.bytes,s.syms.pos256,s.crc,None,br.bit_pos(),br.overran()),
   Ok((block::CompactItem::End(c),_))=>(vec![],vec![],c,None,br.bit_pos(),br.overran()),
   Err((e,s))=>(s.bytes,s.pos256,0,Some(e),br.bit_pos(),br.overran())}}
fn index(d:&[u8])->Vec<u64>{let mut v=vec![];let mut sc=block::ScanScratch::default();let mut p=32u64;
  loop{let o=one(d,p,&mut sc);assert!(o.3.is_none(),"{:?}",o.3);if o.0.is_empty(){p=(o.4+7)/8*8;if p/8+4>=d.len() as u64{return v}p+=32}else{v.push(p);p=o.4}}}
fn main(){
  let a:Vec<String>=std::env::args().collect(); let mode=&a[1]; let arms:Vec<&str>=a[2].split(',').collect();
  let rounds:usize=std::env::var("R").ok().and_then(|x|x.parse().ok()).unwrap_or(11);
  let sel=std::env::var("SEL").unwrap_or_default();
  for f in &a[3..]{ let d=std::fs::read(f).unwrap(); let mut ix=index(&d); let name=f.rsplit('/').next().unwrap();
    if sel=="even"||sel=="odd"{let w=(sel=="odd") as usize; ix=ix.into_iter().enumerate().filter(|(i,_)|i%2==w).map(|x|x.1).collect();}
    let mut sc=block::ScanScratch::default();
    if mode=="check"{ let mut rng=0x9e3779b97f4a7c15u64; let mut n=0;let mut errs=0;
      let mut cmp=|d:&[u8],bit:u64|{set("A");let x=one(d,bit,&mut sc);if x.3.is_some(){errs+=1} for m in &arms{set(m);let y=one(d,bit,&mut sc);let ok=if x.3.is_some(){(&x.3,x.4,x.5)==(&y.3,y.4,y.5)}else{x==y};assert!(ok,"{name} {m} {bit}: sym {} pos {} crc {} err {:?}/{:?} bit {}/{} len {}/{}",x.0==y.0,x.1==y.1,x.2==y.2,x.3,y.3,x.4,y.4,x.0.len(),y.0.len());n+=1}};
      for &b in &ix{cmp(&d,b);}
      for (k,&b) in ix.iter().enumerate().take(12){let s=(b/8) as usize; let e=ix.get(k+1).map_or(d.len(),|&x|(x/8) as usize+8).min(d.len()); let blk=d[s..e].to_vec();
        for t in 0..24{rng^=rng<<13;rng^=rng>>7;rng^=rng<<17; let mut c=blk.clone(); if t%2==0{c.truncate((rng as usize>>8)%blk.len())}else{for z in 0..1+t%5{let q=((rng.rotate_left(z as u32*11)) as usize>>9)%blk.len(); let q=if t%4==1{q%2500.min(blk.len())}else{q}; c[q]^=1<<(rng>>(z*3)&7);}} cmp(&c,b%8);}}
      println!("{name}: {n} comparisons exact, {errs} erroring inputs"); continue;}
    // timing: every arm each round, rotated; per-block times kept when mode=blocks
    let mut buf=block::SymBuf::default(); let na=arms.len(); let mut t=vec![vec![0f64;rounds];na];
    let mut pb=vec![vec![f64::MAX;ix.len()];na]; let mut info=vec![(0u32,0u32,0usize);ix.len()];
    for r in 0..=rounds{ for j in 0..na{ let m=(j+r)%na; set(arms[m]); let s=Instant::now();
       for (i,&b) in ix.iter().enumerate(){ let s1=Instant::now(); let mut br=bits::Bits::at(&d,b);
         match block::read_item_compact_with_scratch(&mut br,9,std::mem::take(&mut buf),&mut sc){Ok((block::CompactItem::Block(s),_))=>{info[i].2=s.syms.bytes.len();buf=s.syms},_=>panic!()}
         let x=s1.elapsed().as_secs_f64(); if x<pb[m][i]{pb[m][i]=x} info[i].0=RUNS.get().0;info[i].1=RUNS.get().1;}
       if r>0{t[m][r-1]=s.elapsed().as_secs_f64()*1e3}}}
    let med=|v:&mut Vec<f64>|{v.sort_by(f64::total_cmp);v[v.len()/2]};
    let ns:usize=info.iter().map(|x|x.2).sum(); let rl=info.iter().map(|x|x.0 as f64).sum::<f64>()/info.iter().map(|x|x.1 as f64).sum::<f64>();
    print!("{name:14} run {rl:5.2} A {:7.2} ms {:.2} ns/sym |",med(&mut t[0].clone()),med(&mut t[0].clone())*1e6/ns as f64);
    for m in 1..na{ let mut q:Vec<f64>=(0..rounds).map(|r|t[m][r]/t[0][r]).collect(); let wins=q.iter().filter(|x|**x<1.).count(); let md=med(&mut q);
      let mut boot:Vec<f64>=vec![];let mut g=88172645463325252u64; for _ in 0..2000{let mut s:Vec<f64>=(0..rounds).map(|_|{g^=g<<13;g^=g>>7;g^=g<<17;q[g as usize%rounds]}).collect();boot.push(med(&mut s));} boot.sort_by(f64::total_cmp);
      print!(" {} {:.4} [{:.3},{:.3}] {}/{} |",arms[m],md,boot[50],boot[1949],wins,rounds);} println!();
    if mode=="blocks"{for i in 0..ix.len(){print!("B {name} {i} sel {} runs {} syms {}",info[i].0,info[i].1,info[i].2);for m in 0..na{print!(" {:.1}",pb[m][i]*1e6)}println!();}}
  }
}
