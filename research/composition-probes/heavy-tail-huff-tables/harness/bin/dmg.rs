#[path="../base/mod.rs"]mod base;#[path="../port/mod.rs"]mod port;
macro_rules! rd{($m:ident,$d:expr,$s:expr)=>{{let mut br=$m::bits::Bits::at($d,32);match $m::block::read_item_compact_with_scratch(&mut br,9,$m::block::SymBuf::default(),$s){Ok(($m::block::CompactItem::Block(c),_))=>(format!("ok {} {}",c.eob,c.orig_ptr),br.bit_pos(),c.syms.bytes,c.syms.pos256),Ok(_)=>("end".into(),br.bit_pos(),vec![],vec![]),Err((k,b))=>(format!("{k:?}"),br.bit_pos(),b.bytes,b.pos256)}}}}
fn main(){let mut x=0x9e3779b97f4a7c15u64;let mut r=move||{x^=x<<13;x^=x>>7;x^=x<<17;x};let(mut sa,mut sb)=(base::block::ScanScratch::default(),port::block::ScanScratch::default());
 let mut m=std::collections::BTreeMap::new();let mut w=0;let mut short=0;
 for p in std::env::args().skip(1){let d=std::fs::read(&p).unwrap();let d=&d[..d.len().min(700_000)];
  for i in 0..700{let mut e=d.to_vec();if i%7==0{e.truncate(200+r() as usize%(d.len()-200))}
   for _ in 0..1+r()%3{let span=if i%2==0{3000}else{e.len()};let k=20+r() as usize%(span.min(e.len())-20);e[k]^=1<<(r()%8)}
   let a=rd!(base,&e,&mut sa);let b=rd!(port,&e,&mut sb);w+=sb.wide as usize;let er=!a.0.starts_with("ok");let n=a.2.len().min(b.2.len());if er&&a.2.len()!=b.2.len(){short+=1}
   let same=a.0==b.0&&a.1==b.1&&a.2[..n]==b.2[..n]&&(er||(a.2.len()==b.2.len()&&a.3==b.3));assert!(same,"{p} {i}: {} {} / {} {}",a.0,a.1,b.0,b.1);*m.entry(a.0.split(' ').next().unwrap().to_string()).or_insert(0)+=1}}
 println!("{m:?} blocks with a wide table: {w}; errors whose discarded partial buffer differs in length: {short}")}
