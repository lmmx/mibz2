//! block -> retained geometry
pub struct Geo{pub m:usize,pub lits:usize,pub strips:usize,
 /// queue position (dense z), of L row j
 pub zofj:Vec<u32>, pub jofz:Vec<u32>, pub phi:Vec<u32>, pub h:Vec<u64>, pub lab:Vec<u8>, pub thin:[u32;256], pub mark:u32,
 /// runs: (label,width) 0 width = strip
 pub recs:Vec<(u8,u8)>, pub plain:Vec<bool>, pub gap:Vec<u32>, pub runstart:Vec<bool>}
pub fn geo(b:&cfe::bz::Block)->Option<Geo>{
    if b.syms.len()<65_000 {return None}
    let runs=cfe::bz::runs(b);
    let p=b.orig_ptr;
    let mut pieces:Vec<(u8,u32,bool,u32)>=vec![];
    let (mut x,mut m)=(0u32,0u32); let mut mark=0;
    for &(c,w) in runs.iter(){
      if w<=16 {if p>=x&&p<x+w{mark=m+p-x} pieces.push((c,w,true,x));m+=w}
      else if p>=x&&p<x+w {
        if p>x{pieces.push((c,p-x,false,x))}
        mark=m; pieces.push((c,1,true,p));m+=1;
        if p+1<x+w{pieces.push((c,x+w-p-1,false,p+1))}
      } else {pieces.push((c,w,false,x))}
      x+=w;
    }
    let n=x as usize;
    if m>256_000 || runs.len()*100>16*900_000 {return None}
    let mut cnt=[0u32;256];let mut thin=[0u32;256];
    for &(c,w,k,_) in &pieces{cnt[c as usize]+=w; if k{thin[c as usize]+=w}}
    let st=|c:&[u32;256]|{let mut t=0;c.map(|w|{let s=t;t+=w;s})};
    let (fa,fz)=(st(&cnt),st(&thin));
    let mu=m as usize;
    let mut ilf=vec![0u32;n]; let mut jof=vec![u32::MAX;n]; let mut sid=vec![u32::MAX;n];
    let mut xof=vec![0u32;mu]; let mut zofj=vec![0u32;mu]; let mut jofz=vec![0u32;mu]; let mut lab=vec![0u8;mu]; let mut gap=vec![0u32;mu]; let mut runstart=vec![false;mu+1];
    let (mut cur,mut zc,mut j,mut g)=(fa,fz,0u32,0u32); let mut recs=vec![];
    for (pi,&(c,w,k,x)) in pieces.iter().enumerate(){
      recs.push((c,if k{w as u8}else{0})); if !k{g+=1}else{runstart[j as usize]=true}
      for t in 0..w{let i=x+t;let y=cur[c as usize];cur[c as usize]+=1;ilf[y as usize]=i;
        if k{jof[i as usize]=j;xof[j as usize]=i;let z=zc[c as usize];zc[c as usize]+=1;zofj[j as usize]=z;jofz[z as usize]=j;lab[j as usize]=c;gap[j as usize]=g;j+=1}else{sid[i as usize]=pi as u32}}
    }
    let mut phi=vec![0u32;mu];let mut h=vec![0u64;mu];let mut plain=vec![false;mu];
    for x in 0..mu{let mut y=xof[x];let mut hh=0u64;let mut l=0;
      loop{let i=ilf[y as usize]; if jof[i as usize]!=u32::MAX{let j0=jof[i as usize] as usize;phi[x]=zofj[j0];hh=(hh^lab[j0] as u64^0x100).wrapping_mul(0x9E3779B97F4A7C15);break}
        hh=(hh^sid[i as usize] as u64).wrapping_mul(0x9E3779B97F4A7C15).rotate_left(23)^0x55;l+=1;y=i}
      h[x]=hh;plain[x]=l==0}
    Some(Geo{m:mu,lits:runs.len(),strips:pieces.iter().filter(|p|!p.2).count(),zofj,jofz,phi,h,lab,thin,mark,recs,plain,gap,runstart})
}
pub mod ooo{
 use std::collections::{BinaryHeap,HashMap}; use std::cmp::Reverse;
 pub struct Level{pub sets:usize,pub ways:usize,tag:Vec<u64>,ready:Vec<u64>,used:Vec<u64>,tick:u64}
 impl Level{pub fn new(sets:usize,ways:usize)->Self{Level{sets,ways,tag:vec![u64::MAX;sets*ways],ready:vec![0;sets*ways],used:vec![0;sets*ways],tick:0}}
  pub fn find(&mut self,l:u64)->Option<u64>{let s=(l as usize%self.sets)*self.ways;self.tick+=1;for w in s..s+self.ways{if self.tag[w]==l{self.used[w]=self.tick;return Some(self.ready[w])}}None}
  pub fn put(&mut self,l:u64,r:u64){let s=(l as usize%self.sets)*self.ways;self.tick+=1;let w=(s..s+self.ways).min_by_key(|&w|self.used[w]).unwrap();self.tag[w]=l;self.ready[w]=r;self.used[w]=self.tick}}
 fn phys(line:u64)->u64{let p=line>>6;let mut h=p.wrapping_mul(0x9E37_79B9_7F4A_7C15);h^=h>>32;(h&0xff_ffff)<<6|line&63}
 pub struct Core{pub l1:Level,pub l2:Level,pub tlb:Level,fills:BinaryHeap<Reverse<u64>>,pub l3lat:u64,
  slot:u64,ret:Vec<u64>,n:usize,lastret:u64,retc:u64,rs:BinaryHeap<Reverse<u64>>,lp:HashMap<u64,u32>,sp:HashMap<u64,u32>,p06:HashMap<u64,u32>,alu:HashMap<u64,u32>,p1:HashMap<u64,u32>,
  pub m1:u64,pub m2:u64,pub mt:u64,pub uops:u64,pub loads:u64}
 #[derive(Clone,Copy,PartialEq)] pub enum P{Alu,Shift,Pop,Store,None}
 impl Core{pub fn new(l3:u64)->Self{Core{l1:Level::new(64,8),l2:Level::new(1024,4),tlb:Level::new(16,4),fills:BinaryHeap::new(),l3lat:l3,slot:0,ret:vec![0;224],n:0,lastret:0,retc:0,rs:BinaryHeap::new(),lp:HashMap::new(),sp:HashMap::new(),p06:HashMap::new(),alu:HashMap::new(),p1:HashMap::new(),m1:0,m2:0,mt:0,uops:0,loads:0}}
  pub fn time(&self)->u64{self.lastret}
  fn mem(&mut self,addr:u64,now:u64)->u64{let line=addr>>6;let mut at=now;self.loads+=1;
   if self.tlb.find(line>>6).is_none(){self.tlb.put(line>>6,0);self.mt+=1;at+=7}
   match self.l1.find(line){Some(r)=>(at+5).max(r+5),None=>{self.m1+=1;
     while let Some(&Reverse(t))=self.fills.peek(){if t<=at{self.fills.pop();}else{break}}
     while self.fills.len()>=12{let Reverse(t)=self.fills.pop().unwrap();at=at.max(t)}
     let p=phys(line);let r=match self.l2.find(p){Some(r)=>(at+9).max(r),None=>{self.m2+=1;let r=at+self.l3lat-5;self.l2.put(p,r);r}};
     self.fills.push(Reverse(r));self.l1.put(line,r);r+5}}}
  pub fn touch(&mut self,addr:u64){let line=addr>>6;if self.l1.find(line).is_none(){self.l1.put(line,0);} let p=phys(line);if self.l2.find(p).is_none(){self.l2.put(p,0)}}
  fn take(m:&mut HashMap<u64,u32>,mut t:u64,cap:u32)->u64{loop{let e=m.entry(t).or_insert(0);if *e<cap{*e+=1;return t}t+=1}}
  /// one issue slot; deps ready times; optional load; op
  pub fn uop(&mut self,dep:u64,load:Option<u64>,agen:u64,p:P)->u64{
   self.uops+=1;let k=self.n%224;let mut is=self.slot/4;is=is.max(self.ret[k]);
   if self.rs.len()>=97{let Reverse(t)=self.rs.pop().unwrap();is=is.max(t)}
   if is>self.slot/4{self.slot=is*4}self.slot+=1;
   let mut t=is+1;let mut start=t;
   if let Some(a)=load{let s=Self::take(&mut self.lp,t.max(agen),2);start=s;let r=self.mem(a,s);t=r;}
   let mut ready=t.max(dep); let done;
   match p{P::None=>{done=ready;}
    P::Alu=>{let s=Self::take(&mut self.alu,ready,4);if load.is_none(){start=s}ready=s;done=ready+1}
    P::Shift=>{let s=Self::take(&mut self.p06,ready,2);Self::take(&mut self.alu,s,4);if load.is_none(){start=s}done=s+1}
    P::Pop=>{let s=Self::take(&mut self.p1,ready,1);Self::take(&mut self.alu,s,4);if load.is_none(){start=s}done=s+3}
    P::Store=>{let s=Self::take(&mut self.sp,ready.max(agen),1);start=s;done=s+1;}}
   self.rs.push(Reverse(start));
   self.lastret=self.lastret.max(done);self.ret[k]=self.lastret;self.n+=1;
   if self.n%65536==0{let c=self.slot/4;for m in [&mut self.lp,&mut self.sp,&mut self.p06,&mut self.alu,&mut self.p1]{m.retain(|&k,_|k+2000>c)}}
   done}
  /// software prefetch: a slot and a load port; retires without its data
  pub fn pf(&mut self,addr:u64){let line=addr>>6;let hit=self.l1.find(line).is_some();let now=self.slot/4+1;let s=Self::take(&mut self.lp,now,2);if !hit{self.mem(addr,s);}self.uop(0,None,0,P::None);}
  pub fn stall(&mut self,until:u64){if until*4>self.slot{self.slot=until*4}}
  pub fn now(&self)->u64{self.slot/4}
 }
}
