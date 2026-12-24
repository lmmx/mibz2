mod base; mod cen;
use std::time::Instant;
fn main(){
 println!("{:<10}{:>7}{:>7}{:>7}{:>6}{:>7}{:>7}{:>7}{:>7}{:>7}{:>6}","file","Msym","scan","e2e","share","ns/sym","sy/lk","%multi","%slow","%oth","blks");
 for p in std::env::args().skip(1){
  let d=std::fs::read(&p).unwrap();
  let go=||{let mut s=base::block::ScanScratch::default();let mut br=base::bits::Bits::at(&d,0);br.bits(24);let l=br.bits(8)-48;let mut b=base::block::SymBuf::default();let(mut n,mut k)=(0,0);
   loop{match base::block::read_item_compact_with_scratch(&mut br,l,b,&mut s){Ok((base::block::CompactItem::Block(x),_))=>{n+=x.syms.bytes.len();k+=1;b=x.syms},_=>break}}(n,k)};
  let mut t=f64::MAX;let mut e=f64::MAX;let mut nk=(0,0);
  for _ in 0..5{let i=Instant::now();nk=go();t=t.min(i.elapsed().as_secs_f64());}
  for _ in 0..3{let i=Instant::now();let o=mibz2::decode(&d).unwrap();e=e.min(i.elapsed().as_secs_f64());drop(o)}
  for r in &cen::huff::T{for c in r{c.store(0,std::sync::atomic::Ordering::Relaxed)}}
  for c in &cen::huff::C{c.store(0,std::sync::atomic::Ordering::Relaxed)}
  {let mut s=cen::block::ScanScratch::default();let mut br=cen::bits::Bits::at(&d,0);br.bits(24);let l=br.bits(8)-48;let mut b=cen::block::SymBuf::default();
   loop{match cen::block::read_item_compact_with_scratch(&mut br,l,b,&mut s){Ok((cen::block::CompactItem::Block(x),_))=>{b=x.syms},_=>break}}}
  let c:Vec<f64>=cen::huff::C.iter().map(|x|x.load(std::sync::atomic::Ordering::Relaxed)as f64).collect();
  let lk:f64=c[..8].iter().sum();let m:f64=c[..4].iter().sum();let sy=c[0]+c[1]+2.*c[2]+3.*c[3]+c[4]+c[5];
  println!("{:<10}{:>7.2}{:>7.1}{:>7.1}{:>6.3}{:>7.2}{:>7.3}{:>7.1}{:>7.2}{:>7.2}{:>6}",p.rsplit('/').next().unwrap().trim_end_matches(".bz2"),nk.0 as f64/1e6,t*1e3,e*1e3,t/e,t*1e9/nk.0 as f64,sy/lk,100.*m/lk,100.*(c[0]+c[4]-c[8])/lk,100.*c[8]/lk,nk.1);
  if std::env::var("T").is_ok(){for(i,r)in cen::huff::T.iter().enumerate(){let v:Vec<f64>=r.iter().map(|x|x.load(std::sync::atomic::Ordering::Relaxed)as f64).collect();let n:f64=v.iter().sum();if n>0.{print!("  [{}: lk {:.1}% sl {:.1}% s/l {:.2}]",["0","1","2","3-4","5-7","8-11","12-19","20-39","40+"][i],100.*n/lk,100.*v[0]/n,(v[0]+v[1]+2.*v[2]+3.*v[3])/n)}}println!()}
 }}
