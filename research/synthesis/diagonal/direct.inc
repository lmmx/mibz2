// Compose the long factor at short-edge birth. We never visit a short path
// in preparation, nor copy its characters into a second pool.
const BITS:U=19;
const LOW:U=(1<<BITS)-1;
struct Words { bytes:V<u8>, offset:V<(U,U)>, todo:V<U> }
impl Words {
 fn intern(&mut self,g:&Pieces,b:&Boundary,tag:U,id:U)->Option<U> {
   if id==0 && tag<256 {return Some(tag)}
   let lo=self.bytes.len() as U;
   if tag<256 {self.bytes.push(tag as u8);}
   else {
     let p=&g.patches[(tag-256) as usize];
     self.bytes.resize(self.bytes.len()+p.n as usize,p.byte as u8);
   }
   if id!=0 {self.todo.push(id);}
   while let Some(a)=self.todo.pop(){
     if a<=256 {self.bytes.push((a-1) as u8);}
     else {let [x,y]=b.list.rules[(a-257) as usize];self.todo.push(y);self.todo.push(x);}
     if self.bytes.len()>1800000{return None}
   }
   let k=self.offset.len() as U;
   if k>=1<<(32-BITS){return None}
   self.offset.push((lo,self.bytes.len() as U-lo));
   Some(k)
 }
}
fn direct(g:&Pieces,b:&mut Boundary,n:U,out:&mut Vec<u8>)->Option<()>{
 // Edge index is F-short rank. Rebase the LS rank intervals on this
 // coordinate, using only the difference script and a side-0 traversal.
 let mut cur=cumulative(&g.counts);
 let m=cur[256];
 let mut jump=vec![0;m as usize];
 let mut x=b.list.h[0];
 let mut diff=0i32;
 for &(l,d) in &b.events {
   if l==END {break}
   if d<0 {
     let mut start=(l as i32+diff) as U;
     let end=start+(-d) as U;
     while start<end {
       if x==END {return None}
       let t=&mut b.list.v[x as usize];
       t.pr[0]=start;
       start+=t.w; x=t.nx[0];
     }
     if start!=end{return None}
   }
   diff-=d;
 }
 if x!=END || diff!=0 || b.root>=b.ports{return None}
 let mut words=Words{bytes:(0..=255).collect(),offset:(0..256).map(|j|(j,1)).collect(),todo:vec![]};
 let (mut i,mut j,mut sl,mut v,mut f,mut left,mut word,mut old,mut prev,mut begin)=(0,0,0,b.list.h[1],0,0,0,END,END,END);
 let mut gate=0;
 let mut consumed=m;
 for &(a,tag) in &g.thin {
   let mut w=a&255;
   let ord=&mut cur[(a>>8) as usize];
   if tag==256 {begin=*ord;} // predecessor of primary, first arrival p
   while w!=0 {
     while b.events[j].0==i {
       let d=b.events[j].1;
       if d<0 {f+=(-d) as U;} else {gate=d as U;}
       j+=1;
     }
     let qty;let dest;let id;
     if gate>0 {
       if left==0 {
         if v==END {return None}
         let t=b.list.v[v as usize];
         left=t.w; sl=t.pr[0]; word=t.id;
         if !matches!(word,1..){return None}
         v=t.nx[1];
       }
       qty=w.min(gate).min(left);
       id=word;dest=sl;
       sl+=qty;left-=qty;gate-=qty;
     } else {
       qty=w.min(b.events[j].0-i);
       dest=f;f+=qty;id=0;
     }
     if qty==0 || dest+qty>m {return None}
     let label=if tag<256 && id==0 {tag} else {
       if old!=tag || prev!=id {
         old=tag;prev=id;
         let code=words.intern(g,b,tag,id)?;
         // offset is append-only. Literal codes are never interned here.
         debug_assert_eq!(code+1,words.offset.len() as U);
       }
       let code=words.offset.len() as U-1;
       let pre=if tag<256{1}else{g.patches[(tag-256) as usize].n};
       let add=words.offset[code as usize].1-pre;
       if add>(n-consumed)/qty{return None}
       consumed+=add*qty;
       code
     };
     let e=(label<<BITS)|dest;
     if qty==1 {jump[*ord as usize]=e;} else {
       for (z,t) in jump[*ord as usize..(*ord+qty) as usize].iter_mut().enumerate(){*t=e+z as U;}
     }
     *ord+=qty; i+=qty; w-=qty;
   }
 }
 if consumed!=n || i!=m || begin==END || left!=0 || v!=END{return None}
 out.clear();out.reserve(g.expect as usize);
 let mut u=begin;
 for k in 0..m {
   if u==begin && k>0 {return None}
   let y=jump[u as usize];u=y&LOW;
   let id=y>>BITS;
   if id<256 {out.push(id as u8);}
   else {
     let (a,h)=words.offset[id as usize];
     out.extend_from_slice(&words.bytes[a as usize..(a+h) as usize]);
   }
 }
 (u==begin && out.len()==g.expect as usize).then_some(())
}
pub fn run(r:&Runs,n:usize,p:U,out:&mut Vec<u8>)->Option<()> {
 if !(65536..=900000).contains(&n) || r.records().len()>260000{return None}
 let c=cumulative(r.diag_counts());
 let g=collect(r.records(),&c,p)?;
 let mut b=boundary(&g.thick,n as U,p)?;
 direct(&g,&mut b,n as U,out)
}
