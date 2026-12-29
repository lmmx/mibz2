fn main(){let a:Vec<String>=std::env::args().collect();let d=std::fs::read(&a[1]).unwrap();let w:usize=a[2].parse().unwrap();let mut out=vec![1u8;a[3].parse().unwrap()];
let mut line=String::new();let mut warm=true;
while{line.clear();std::io::stdin().read_line(&mut line).unwrap()>0}{let t=std::time::Instant::now();let n=mibz2::placed::contiguous::try_decode_into(&d,&mut out,w).unwrap();let e=t.elapsed().as_secs_f64()*1e3;
let mut h=0u64;if warm{for c in out[..n].chunks_exact(8){h=(h^u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(0x100000001b3).rotate_left(5);}warm=false;}println!("{e} {n} {h:x}");}}
