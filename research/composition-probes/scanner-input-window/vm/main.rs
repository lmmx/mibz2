use std::io::Read;use std::sync::atomic::Ordering::*;use std::sync::Arc;use std::time::Instant;
#[derive(Clone)]struct D(Arc<Vec<u8>>);impl AsRef<[u8]> for D{fn as_ref(&self)->&[u8]{&self.0}}
fn main(){let a:Vec<String>=std::env::args().collect();
let copies:usize=a[2].parse().unwrap();let threads:usize=a[3].parse().unwrap();let reps:usize=a[4].parse().unwrap();
mibz2::parallel::NOWORK.store(a[5]=="nowork",SeqCst);
let one=std::fs::read(&a[1]).unwrap();let mut v=Vec::new();for _ in 0..copies{v.extend_from_slice(&one);}let d=D(Arc::new(v));
let mut buf=vec![0u8;1<<20];

for r in 0..reps+1{let t=Instant::now();let mut b=mibz2::BzReader::parallel(std::io::Cursor::new(d.clone()),threads);
let mut tot=0u64;let mut first=0.0;loop{let n=b.read(&mut buf).unwrap();if n==0{break;}if tot==0{first=t.elapsed().as_secs_f64()*1e3;}tot+=n as u64;}
drop(b);let w=t.elapsed().as_secs_f64()*1e3;
if r>0{println!("{:.3} {:.3} {:.3} {}",w,mibz2::parallel::SCAN_NS.load(SeqCst) as f64/1e6,first,tot);}}}
