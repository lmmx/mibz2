use c::*;
// builds the link table by (A) 32-wide unconditional copies in x order, two-ended ordinals, then (F) the fix-up list; compares with truth
fn main(){let a:Vec<String>=std::env::args().collect();let d=std::fs::read(&a[1]).unwrap();let every:usize=a[2].parse().unwrap();
 let(mut nb,mut bad,mut k)=(0,0u64,0);let(mut recs,mut cont,mut tail,mut segs,mut maxfix)=(0usize,0usize,0usize,0usize,0usize);let mut lit=0usize;
 for b in cfe::bz::blocks(&d).iter(){let Some(g)=geo(b) else{continue};k+=1;if k%every!=0{continue}nb+=1;let m=g.m;lit+=g.lits;
  let mut q=vec![0xDEADu16;1<<19];let mut za=vec![0u32;m];let mut cut=vec![false;m+1];
  {let mut cur=[0u32;256];let mut end=[0u32;256];let mut ch=0u32;let mut ep=[usize::MAX;256];
   for j in 0..m{let a=g.lab[j] as usize;let z=g.zofj[j] as usize;if cur[a]==end[a]{cur[a]=ch*1024;end[a]=cur[a]+1008;ch+=1;cut[z]=true}if ep[a]!=j>>16{ep[a]=j>>16;cut[z]=true}za[z]=cur[a];q[cur[a] as usize]=j as u16;cur[a]+=1}}
  segs+=cut[..m].iter().filter(|&&c|c).count();
  let mut code=std::collections::HashMap::new();
  let truth:Vec<u64>=(0..m).map(|x|{let j=g.jofz[g.phi[x] as usize];let n=code.len() as u64;let c=*code.entry((g.h[x],g.lab[j as usize])).or_insert(n);c<<32|j as u64}).collect();
  // bands in z order, then pieces
  let mut inv=vec![0u32;m];for x in 0..m{inv[g.phi[x] as usize]=x as u32}
  let same=|z:usize|inv[z]==inv[z-1]+1&&truth[inv[z] as usize]>>32==truth[inv[z-1] as usize]>>32;
  let mut rec=vec![];let mut fix=vec![];let mut s=0;let mut first=true;
  for z in 1..=m{let brk=z==m||!same(z);if brk||cut[z]{let x=inv[s] as usize;let hi=truth[x]&!0xffffu64;let r=(za[s] as usize,x,z-s,hi);if first{rec.push(r)}else{fix.push(r)}first=brk;s=z}}
  cont+=fix.len();rec.sort_by_key(|r|r.1);recs+=rec.len();
  let mut t=vec![u64::MAX;m+32];
  for &(qa,x,w,hi) in &rec{for o in 0..32{t[x+o]=hi|q[qa+o] as u64}if w>32{fix.push((qa+32,x+32,w-32,hi));tail+=1}}
  maxfix=maxfix.max(fix.len());
  for &(qa,x,w,hi) in &fix{for o in 0..w{t[x+o]=hi|q[qa+o] as u64}}
  bad+=(0..m).filter(|&x|t[x]!=truth[x]).count() as u64;}
 let n=nb as f64;println!("blocks {nb} wrong rows {bad}; a block: literals {:.0} records {:.0} continuations {:.0} tails {:.0} segments {:.0}; most fix-ups {maxfix}",lit as f64/n,recs as f64/n,cont as f64/n,tail as f64/n,segs as f64/n);}
