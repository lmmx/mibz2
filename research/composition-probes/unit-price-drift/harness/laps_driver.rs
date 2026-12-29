#![allow(static_mut_refs)]
// laps FILE REPS CAP OUT raise:fast ...   arms interleaved in one process, order rotated
use std::io::Write;
fn main(){let a:Vec<String>=std::env::args().collect();let d=std::fs::read(&a[1]).unwrap();let reps:usize=a[2].parse().unwrap();
let mut out=vec![1u8;a[3].parse().unwrap()];
let arms:Vec<(u32,bool)>=a[5..].iter().map(|s|{let(x,y)=s.split_once(':').unwrap();(x.parse().unwrap(),y=="1")}).collect();
let mut best:Vec<Vec<([u64;14],[u64;8])>>=vec![vec![];arms.len()];let mut hash=vec![];
for r in 0..=reps{for q in 0..arms.len(){let j=(q+r)%arms.len();mibz2::laps::config(arms[j].0,arms[j].1);
unsafe{mibz2::laps::ROWS.clear();}
let n=mibz2::placed::contiguous::try_decode_into(&d,&mut out,1).expect("route");
if r==0{let mut h=0xcbf29ce484222325u64;for c in out[..n].chunks(8){let mut w=[0u8;8];w[..c.len()].copy_from_slice(c);h=(h^u64::from_le_bytes(w)).wrapping_mul(0x100000001b3);}hash.push(h);continue}
let rows=unsafe{&mibz2::laps::ROWS};
if best[j].is_empty(){best[j]=rows.clone();}else{for(b,x)in best[j].iter_mut().zip(rows){for i in 0..14{b.0[i]=b.0[i].min(x.0[i]);}}}}}
assert!(hash.iter().all(|&h|h==hash[0]));eprintln!("arms agree {:016x}",hash[0]);
let mut f=std::io::BufWriter::new(std::fs::File::create(&a[4]).unwrap());
for(j,b)in best.iter().enumerate(){for(x,c)in b{let s:Vec<String>=std::iter::once(j as u64).chain(x.iter().copied()).chain(c.iter().copied()).map(|v|v.to_string()).collect();writeln!(f,"{}",s.join("\t")).unwrap();}}}
