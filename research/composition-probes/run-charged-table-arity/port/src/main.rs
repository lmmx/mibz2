#![allow(dead_code)]
// Production's scan against the ported patch's, in one process: `cmp FILE..` (SEL=even|odd)
use std::time::Instant;
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum ErrorKind{NoSymbols,BadBlockMagic,Randomised,BadOrigPtr,BadGroups,BadSelectors,BadSelector,BadCodeLength,BadHuffmanCode,SelectorOverrun,Truncated}
mod base{pub use super::ErrorKind;pub mod bits;pub mod block;pub mod huff;}
mod new{pub use super::ErrorKind;pub mod bits;pub mod block;pub mod huff;}
macro_rules! arm{($n:ident,$m:ident)=>{fn $n(d:&[u8],bit:u64,b:&mut(Vec<u8>,Vec<u32>),sc:&mut $m::block::ScanScratch)->(Option<ErrorKind>,u64,bool){
 let mut br=$m::bits::Bits::at(d,bit);let mut sb=$m::block::SymBuf::default();sb.bytes=std::mem::take(&mut b.0);sb.pos256=std::mem::take(&mut b.1);
 match $m::block::read_item_compact_with_scratch(&mut br,9,sb,sc){Ok(($m::block::CompactItem::Block(s),_))=>{*b=(s.syms.bytes,s.syms.pos256);(None,br.bit_pos(),br.overran())}
 Ok((_,s))=>{let mut s=s.unwrap();s.clear();*b=(s.bytes,s.pos256);(None,br.bit_pos(),br.overran())}
 Err((e,s))=>{*b=(s.bytes,s.pos256);(Some(e),br.bit_pos(),br.overran())}}}}}
arm!(old,base);arm!(port,new);
fn main(){let sel=std::env::var("SEL").unwrap_or_default();
 for f in std::env::args().skip(1){let d=std::fs::read(&f).unwrap();let(mut so,mut sn)=(base::block::ScanScratch::default(),new::block::ScanScratch::default());
  let(mut x,mut y)=((vec![],vec![]),(vec![],vec![]));let mut ix=vec![];let mut p=32u64;let mut kinds=[0usize;3];let mut errs=0;
  loop{let a=old(&d,p,&mut x,&mut so);let b=port(&d,p,&mut y,&mut sn);assert!(a==b&&x==y);assert!(a.0.is_none());
   if x.0.is_empty(){p=(a.1+7)/8*8;if p/8+4>=d.len() as u64{break}p+=32;continue}
   let n=x.0.len();let mut left=n;for &(g,m) in sn.runs(){let t=(m as usize*50).min(left);kinds[sn.kinds(g as usize).kind()]+=t;left-=t;if left==0{break}}
   ix.push(p);p=a.1}
  let mut g=0x9e3779b97f4a7c15u64;for k in 0..ix.len().min(40){let s=(ix[k]/8)as usize;let e=ix.get(k+1).map_or(d.len(),|&v|(v/8)as usize+8).min(d.len());
   for t in 0..24usize{g^=g<<13;g^=g>>7;g^=g<<17;let mut c=d[s..e].to_vec();let l=c.len();if t%2==0{c.truncate((g>>8)as usize%l)}else{for z in 0..1+t%5{let q=(g.rotate_left(z as u32*11)>>9)as usize%l;let q=if t%4==1{q%2500.min(l)}else{q};c[q]^=1<<(g>>(z*3)&7);}}
    let a=old(&c,ix[k]%8,&mut x,&mut so);let b=port(&c,ix[k]%8,&mut y,&mut sn);assert!(a==b&&(a.0.is_some()||x==y));errs+=a.0.is_some() as usize;}}
  if sel=="odd"{ix=ix.into_iter().skip(1).step_by(2).collect()}
  let mut q=vec![];let mut o=vec![];for r in 0..13{let mut t=[0f64;2];for j in 0..2{let w=(j+r)%2;let s=Instant::now();for &b in &ix{if w==0{old(&d,b,&mut x,&mut so);}else{port(&d,b,&mut y,&mut sn);}}t[w]=s.elapsed().as_secs_f64()*1e3}if r>1{q.push(t[1]/t[0]);o.push(t[0])}}
  let wins=q.iter().filter(|v|**v<1.).count();q.sort_by(f64::total_cmp);o.sort_by(f64::total_cmp);let n=(kinds[0]+kinds[1]+kinds[2])as f64;
  println!("{:14} old {:7.2} ms  port/old {:.4} (min {:.3} max {:.3}) {wins}/11 | symbols packed {:.3} single {:.3} compared {:.3} | {errs} damaged inputs alike",f.rsplit('/').next().unwrap(),o[5],q[5],q[0],q[10],kinds[0] as f64/n,kinds[1] as f64/n,kinds[2] as f64/n);}}
