mod bz;
use c::ooo::*; use cfe_sim::predict::Predictor; use std::collections::HashMap;
struct Tab { next: Vec<u32>, code: Vec<u32>, len: Vec<u32>, root: usize, strips: usize, bands: usize }
fn build(runs: &[(u8,u32)], p: usize, limit: u32) -> Tab {
    let n: usize = runs.iter().map(|r| r.1 as usize).sum();
    let mut l = vec![0u8; n]; let mut keep = vec![false; n]; let mut runid = vec![0u32; n];
    let mut x = 0; let mut strips = 0;
    for (i,&(c,w)) in runs.iter().enumerate() {
        let w = w as usize;
        l[x..x+w].fill(c); runid[x..x+w].fill(i as u32);
        if w as u32 <= limit { keep[x..x+w].fill(true) } else { strips += 1; }
        x += w;
    }
    keep[p] = true;
    let mut cnt = [0usize; 257]; for &c in &l { cnt[c as usize + 1] += 1; } for a in 0..256 { cnt[a+1] += cnt[a]; }
    let mut tt = vec![0u32; n]; let mut w = cnt;
    for (i,&c) in l.iter().enumerate() { tt[w[c as usize]] = i as u32; w[c as usize] += 1; }
    let mut rank = vec![u32::MAX; n]; let mut m = 0; let mut rows = Vec::new();
    for i in 0..n { if keep[i] { rank[i] = m; m += 1; rows.push(i as u32); } }
    let m = m as usize;
    let (mut next, mut code, mut len) = (vec![0u32; m], vec![0u32; m], Vec::new());
    let mut prev = (u64::MAX, 0u32, 0u8, 0u32, 0u32); // hash, final y, byte
    for r in 0..m {
        let mut y = rows[r]; let mut h = 1469598103934665603u64; let mut k = 0u32;
        let lp; 
        loop {
            let q = tt[y as usize]; k += 1;
            if keep[q as usize] { lp = (q, y); break; }
            h = (h ^ runid[q as usize] as u64).wrapping_mul(1099511628211).rotate_left(23);
            y = q;
        }
        let c = l[lp.0 as usize];
        next[r] = rank[lp.0 as usize];
        // same band: same strips, last F row consecutive, same byte, row adjacent
        let same = r > 0 && prev.0 == h && prev.1 + 1 == lp.1 && prev.2 == c && prev.3 + 1 == rows[r] && prev.4 == k;
        if !same { len.push(k); }
        code[r] = len.len() as u32 - 1;
        prev = (h, lp.1, c, rows[r], k);
    }
    Tab { next, code, bands: len.len(), len, root: rank[p] as usize, strips }
}

struct K{core:Core,p:Predictor,miss:u64}
impl K{ fn br(&mut self,pc:u64,taken:bool,dep:u64){let d=self.core.uop(dep,None,0,P::Alu); if !self.p.branch(pc,pc+0x80,taken){self.miss+=1;self.core.stall(d+15);} }
 fn u(&mut self,n:usize){for _ in 0..n{self.core.uop(0,None,0,P::Alu);}}
 fn ld(&mut self,a:u64,dep:u64)->u64{self.core.uop(0,Some(a),dep,P::None)}
 fn alu(&mut self,dep:u64)->u64{self.core.uop(dep,None,0,P::Alu)}
 fn st(&mut self,a:u64,dep:u64,ag:u64){self.core.uop(dep,None,ag,P::Store);self.core.touch(a);} }
const TA:u64=0x1000_0000; const BM:u64=0x80_0000; const AN:u64=0x90_0000; const SL:u64=0xa0_0000; const LE:u64=0xc0_0000; const SH:u64=0xd0_0000;
fn main(){
 let d=std::fs::read("/home/user/mibz2/corpora/wikidata.bz2").unwrap();
 let blocks=bz::blocks(&d);
 let step:usize=std::env::args().nth(1).unwrap().parse().unwrap(); let l3:u64=std::env::args().nth(2).unwrap().parse().unwrap(); let pf=std::env::args().nth(3).unwrap()=="1";
 let bs:Vec<_>=blocks.iter().filter(|b|b.syms.len()>60_000).step_by(step).filter_map(|b|{let r=bz::runs(b);let n:usize=r.iter().map(|r|r.1 as usize).sum();(n>=880_000&&r.len()<100_000).then_some((b.orig_ptr,r))}).collect();
 let nb=bs.len() as f64;
 for (limit,w0) in [(32u32,8usize),(32,12),(48,8),(48,12)]{
  let (mut cy,mut ms,mut sl,mut m2,mut sg,mut scan,mut rows,mut hops)=(0.,0.,0.,0.,0.,0.,0.,0.);
  for (p,r) in &bs{
   let mut t=build(r,*p as usize,limit); let m=t.next.len();
   let mut kk=K{core:Core::new(l3),p:Predictor::default(),miss:0};
   for x in (0..m).step_by(16){kk.core.touch(TA+4*x as u64);}
   // scan
   for x in (0..m).step_by(32){ kk.core.touch(TA+4*x as u64);kk.core.touch(TA+4*x as u64+64); for i in 0..4{kk.ld(TA+4*(x+8*i) as u64,0);} kk.u(19); kk.core.touch(BM+x as u64/8);}
   let t0=kk.core.time(); scan+=t0 as f64;
   // segments
   let mut seg=Vec::new(); let mut at=vec![u32::MAX;m]; let mut x=0;
   while x<m{let mut e=x+1;while e<m&&t.next[e]==t.next[e-1]+1&&t.code[e]==t.code[x]{e+=1} if e-x>=w0&&t.len[t.code[x] as usize]<=15{for i in x..e{at[i]=seg.len() as u32} seg.push((x,e-x));} x=e;}
   sg+=seg.len() as f64;
   let mut done=vec![false;seg.len()]; let mut pair:HashMap<(u32,u32),u32>=HashMap::new();
   let mut word=usize::MAX; let mut wd=0u64;
   let mut start_of=HashMap::new(); for (i,s) in seg.iter().enumerate(){start_of.insert(s.0,i);}
   let mut order:Vec<usize>=(0..seg.len()).collect(); order.dedup();
   for i in 0..seg.len(){
     if pf{ if let Some(q)=seg.get(i+8){ kk.u(3); let e=kk.ld(TA+4*q.0 as u64,0); kk.alu(e); let r=t.next[q.0]; kk.core.pf(TA+4*r as u64); if (r as usize%16)+q.1>16{kk.core.pf(TA+4*(r as u64+16));} } }
     if done[i]{continue}
     let (x,_)=seg[i];
     // next set bit of the bitmap: words walked one at a time, then blsr/tzcnt
     while word!=x/64{ word=if word==usize::MAX{0}else{word+1}; wd=kk.ld(BM+8*word as u64,0); let more=(word==x/64); kk.u(1); kk.br(0x100,!more,wd); }
     wd=kk.alu(wd); let xr=kk.alu(wd); kk.u(2);
     let more=i+1<seg.len()&&seg[i+1..].iter().take(8).enumerate().any(|(k,s)|!done[i+1+k]&&s.0/64==x/64); 
     let mut stack=vec![(i,xr)]; let mut tops=vec![];
     // walk to the end of the unprocessed chain
     loop{ let (j,xd)=*stack.last().unwrap(); let e=kk.ld(TA+4*seg[j].0 as u64,xd); let r=kk.alu(e); tops.push(r); let rr=t.next[seg[j].0] as usize; let b=kk.ld(BM+rr as u64/8,r); let b=kk.alu(b);
       let k=at[rr]; let go=k!=u32::MAX&&!done[k as usize]&&!stack.iter().any(|s|s.0==k as usize)&&stack.len()<40;
       kk.br(0x200,go,b); if !go{break}
       // (a target inside a run, not at its start, costs a search back to its start: three more slots)
       kk.u(5); kk.core.uop(0,None,0,P::Store); stack.push((k as usize,kk.core.time().min(r+3))); }
     let depth=stack.len();
     for (q,(j,xd)) in stack.into_iter().rev().enumerate(){ if done[j]{continue} done[j]=true; let (x,w)=seg[j]; let c=t.code[x];
       let rd=if q==0{tops[depth-1]}else{let e=kk.ld(TA+4*x as u64,xd);kk.alu(e)};
       // width from the bitmap
       let b=kk.ld(BM+x as u64/8,xd); let b=kk.alu(b);kk.u(1); let wr=kk.alu(b);
       let mut a=0;
       while a<w{ let r=t.next[x+a] as usize; let dcode=t.code[r]; let mut b=a+1; while b<w&&t.next[x+b]==t.next[x+b-1]+1&&t.code[r+b-a]==dcode{b+=1} let piece=b-a;
         let an=kk.ld(AN+r as u64/8,rd);kk.u(2); let hit=r<=t.root&&t.root<r+piece; kk.br(0x300,hit,an);
         if hit{a=b;continue}
         let tr=kk.ld(TA+4*r as u64,rd); let dc=kk.alu(tr); let l1=kk.ld(LE+c as u64,0); let l2=kk.core.uop(l1,Some(LE+dcode as u64),dc,P::Alu);
         let ok=t.len[c as usize]+t.len[dcode as usize]<=16;
         kk.br(0x400,piece<w0||!ok,l2);
         if piece<w0||!ok{ // which rows part: find the piece's end by the same vector test
            let v=piece.div_ceil(8); for z in 0..v{let l=kk.ld(TA+4*(r+8*z) as u64,rd);kk.u(2);kk.br(0x480,z+1<v,l);} kk.u(4); a=b;continue}
         // the word, its length, the code
         let s1=kk.ld(SL+16*c as u64,0);let sh=kk.ld(SH+16*t.len[c as usize] as u64,l1);let s2=kk.ld(SL+16*dcode as u64,dc);let s2=kk.alu(s2.max(sh));let s2=kk.alu(s2.max(s1));
         let znew=match pair.get(&(c,dcode)){Some(&z)=>z,None=>{let z=t.len.len() as u32;t.len.push(t.len[c as usize]+t.len[dcode as usize]);pair.insert((c,dcode),z);z}};
         kk.st(SL+16*znew as u64,s2,0);kk.st(LE+znew as u64,l2,0);let add=kk.alu(dc);let add=kk.alu(add);let bc=kk.alu(dc);kk.u(1);
         let tmp:Vec<u32>=(0..piece).map(|i|t.next[r+i]).collect();
         let v=piece.div_ceil(8); let parts=b<w;
         for z in 0..v{let l=kk.ld(TA+4*(r+8*z) as u64,rd);let y=kk.alu(l.max(bc));let y2=kk.alu(y);kk.br(0x500,parts&&z+1==v,y2);let y=kk.alu(l.max(add));kk.st(TA+4*(x+a+8*z) as u64,y,0);kk.u(1); if !(parts&&z+1==v){kk.br(0x600,z+1<v,wr);}}
         if !parts{kk.u(3)}else{kk.u(8)}
         for i in 0..piece{t.next[x+a+i]=tmp[i];t.code[x+a+i]=znew;}
         a=b;
         if a<w{let e=kk.ld(TA+4*(x+a) as u64,0);kk.alu(e);}
       }
       kk.br(0x700,q+1<depth,0);
     }
     let _=more; let _=pf;
   }
   cy+=(kk.core.time()-t0) as f64; ms+=kk.miss as f64; sl+=kk.core.uops as f64; m2+=kk.core.m2 as f64; rows+=m as f64;
   let mut x=t.root; loop{hops+=1.;x=t.next[x] as usize;if x==t.root{break}}
  }
  println!("L{limit} W{w0} l3={l3}: rows {:.0} segments {:.0} | scan {:.0} cycles ({:.2} a row) | splices {:.0} cycles = {:.1} a segment, {:.2} missed a segment, L2 misses {:.0}, slots {:.0} | hops {:.0}",rows/nb,sg/nb,scan/nb,scan/rows,cy/nb,cy/sg,ms/sg,m2/nb,sl/nb,hops/nb);
 }
}
