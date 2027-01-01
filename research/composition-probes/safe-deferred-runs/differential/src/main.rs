use std::io::{Read,BufRead,Cursor,Write};
struct R(u64); impl R{fn n(&mut self,m:usize)->usize{self.0^=self.0<<13;self.0^=self.0>>7;self.0^=self.0<<17;(self.0%(m as u64)) as usize}}
fn gen(r:&mut R)->Vec<u8>{let total=[1000,60_000,300_000,900_000,2_500_000][r.n(5)];let a=[1,2,3,256][r.n(4)];let hi=[5,20,70,300,4096,400_000][r.n(6)];let mix=r.n(4);
 let mut o=Vec::new();while o.len()<total{if mix>0&&r.n(4)<mix-1+0{let k=1+r.n(3000);for _ in 0..k{let b=r.n(97) as u8;o.push(b)}}let c=r.n(a) as u8;let l=1+r.n(hi);o.resize(o.len()+l,c);}o}
fn bz(d:&[u8],l:u32)->Vec<u8>{let mut e=bzip2::write::BzEncoder::new(Vec::new(),bzip2::Compression::new(l));e.write_all(d).unwrap();e.finish().unwrap()}
fn rd(mut f:Box<dyn BufRead>,mode:usize,cap:usize)->(Vec<u8>,String){let mut o=Vec::new();let e;
 match mode{0=>{e=f.read_to_end(&mut o).err()}1=>{let mut b=vec![0;cap];loop{match f.read(&mut b){Ok(0)=>{e=None;break}Ok(n)=>o.extend_from_slice(&b[..n]),Err(x)=>{e=Some(x);break}}}}
 _=>{loop{let n=match f.fill_buf(){Ok(b)=>{let n=b.len().min(cap);o.extend_from_slice(&b[..n]);n}Err(x)=>{e=Some(x);break}};if n==0{e=None;break}f.consume(n);}}}
 (o,e.map(|x|format!("{:?} {}",x.kind(),x)).unwrap_or_default())}
fn main(){let seed:u64=std::env::args().nth(1).unwrap().parse().unwrap();let secs:u64=std::env::args().nth(2).unwrap().parse().unwrap();
 let mut r=R(seed*7919+1);let t=std::time::Instant::now();let(mut n,mut errs,mut far)=(0u64,0u64,0u64);
 while t.elapsed().as_secs()<secs{let d=gen(&mut r);let mut z=bz(&d,1+r.n(9) as u32);if r.n(3)==0{let d2=gen(&mut r);z.extend(bz(&d2,1+r.n(9) as u32));}
  if d.len()>40*z.len(){far+=1}
  for dmg in 0..8{let mut y=z.clone();match dmg{0=>{}1=>{let k=r.n(y.len());y.truncate(k)}2=>{y.push(7)}_=>{for _ in 0..1+r.n(2){let i=if r.n(2)==0{r.n(y.len())}else{10+r.n(4)};let i=i.min(y.len()-1);y[i]^=1<<r.n(8)}}}
   let f=|x:Result<Vec<u8>,String>|x; let a=f(old::decode(&y).map_err(|e|format!("{e:?}")));let b=f(new::decode(&y).map_err(|e|format!("{e:?}")));
   if a!=b{std::fs::write("/tmp/w/bad.bz2",&y).unwrap();panic!("decode {:?} {:?}",a.err(),b.err())} n+=1; if a.is_err(){errs+=1}
   let th=1+r.n(4);let a=old::decode_parallel(&y,th).map_err(|e|format!("{e:?}"));let b=new::decode_parallel(&y,th).map_err(|e|format!("{e:?}"));
   if a!=b{std::fs::write("/tmp/w/bad.bz2",&y).unwrap();panic!("par {th}")} n+=1;
   let mode=r.n(3);let cap=[3000,65536,1<<20][r.n(3)];let th=r.n(5);
   let (a,b)=if th==0{(rd(Box::new(old::BzReader::new(Cursor::new(y.clone()))),mode,cap),rd(Box::new(new::BzReader::new(Cursor::new(y.clone()))),mode,cap))}else{(rd(Box::new(old::BzReader::parallel(Cursor::new(y.clone()),th)),mode,cap),rd(Box::new(new::BzReader::parallel(Cursor::new(y.clone()),th)),mode,cap))};
   if a!=b{std::fs::write("/tmp/w/bad.bz2",&y).unwrap();panic!("reader th{th} mode{mode} cap{cap} {} {} | {} | {}",a.0.len(),b.0.len(),a.1,b.1)} n+=1;}}
 println!("seed {seed}: {n} comparisons, {errs} damaged inputs refused, {far} far-expanding files");}
