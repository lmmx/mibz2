#[path="../base/mod.rs"]mod base;#[path="../l1/mod.rs"]mod l1;#[path="../tabl/mod.rs"]mod tabl;#[path="../port/mod.rs"]mod port;
use std::time::Instant;
macro_rules! arm{($m:ident)=>{{fn go(d:&[u8],h:bool)->(u64,u64,usize){let mut s=$m::block::ScanScratch::default();let mut br=$m::bits::Bits::at(d,0);br.bits(24);let l=br.bits(8)-48;let mut b=$m::block::SymBuf::default();let(mut x,mut n)=(0u64,0);
 loop{match $m::block::read_item_compact_with_scratch(&mut br,l,b,&mut s){Ok(($m::block::CompactItem::Block(c),_))=>{b=c.syms;n+=b.bytes.len();if h{for q in b.bytes.iter().map(|&q|q as u64).chain(b.pos256.iter().map(|&q|q as u64)).chain([br.bit_pos()]){x=(x^q).wrapping_mul(0x100000001b3).rotate_left(5)}}},Ok(($m::block::CompactItem::End(_),q))=>{b=q.unwrap();let e=(br.bit_pos()+7)/8;if e as usize+4>=d.len(){break}br=$m::bits::Bits::at(d,e*8);br.bits(24);br.bits(8);},_=>break}}(x,br.bit_pos(),n)} (stringify!($m),go as fn(&[u8],bool)->(u64,u64,usize))}}}
fn main(){let arms=[arm!(base),arm!(l1),arm!(tabl),arm!(port)];if let Ok(t)=std::env::var("TH"){{let v=t.parse().unwrap();tabl::huff::TH.store(v,std::sync::atomic::Ordering::Relaxed);}}let r:usize=std::env::var("R").map_or(21,|x|x.parse().unwrap());
  if let Ok(t)=std::env::var("TH"){{let v=t.parse().unwrap();tabl::huff::TH.store(v,std::sync::atomic::Ordering::Relaxed);}} if let Ok(a)=std::env::var("ONLY"){for p in std::env::args().skip(1){let d=std::fs::read(&p).unwrap();std::hint::black_box(arms.iter().find(|x|x.0==a).unwrap().1(&d,false));}return}
 print!("{:<14}{:>9}","file","base ms");for a in &arms[1..]{print!("{:>16}",a.0)}println!();
 for p in std::env::args().skip(1){let d=std::fs::read(&p).unwrap();let w=arms[0].1(&d,true);for a in &arms{assert_eq!(a.1(&d,true),w,"{} {}",a.0,p)}let nw=0;
  let mut t=vec![vec![];arms.len()];for k in 0..r{for j in 0..arms.len(){let i=(j+k)%arms.len();let i=if k%2==1{arms.len()-1-i}else{i};let c=Instant::now();std::hint::black_box(arms[i].1(&d,false));t[i].push(c.elapsed().as_secs_f64()*1e3)}}
  let med=|v:&mut Vec<f64>|{v.sort_by(f64::total_cmp);v[v.len()/2]};
  print!("{:<14}{:>9.2}",p.rsplit('/').next().unwrap(),med(&mut t[0].clone()));
  for i in 1..arms.len(){let mut q:Vec<f64>=t[i].iter().zip(&t[0]).map(|(a,b)|a/b).collect();let w=q.iter().filter(|x|**x<1.).count();print!("{:>10.4} {:>2}/{}",med(&mut q),w,r)}println!("  wide={nw}")}}
