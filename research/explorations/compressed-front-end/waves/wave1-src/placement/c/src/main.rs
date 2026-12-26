use std::collections::BTreeMap;
const L16:u32=16;
fn main(){
  let d=std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
  let every:usize=std::env::args().nth(2).map_or(1,|x|x.parse().unwrap());
  let bl=cfe::bz::blocks(&d);
  let mut acc:BTreeMap<&'static str,f64>=BTreeMap::new();
  let mut nb=0;
  let mut hist_m=vec![];
  let mut per=vec![];
  let mut spanhist=[0u64;12];
  let mut qmax=0u32;
  for (bi,b) in bl.iter().enumerate(){
    if b.syms.len()<65_000 {continue}
    let runs=cfe::bz::runs(b);
    let n:u32=runs.iter().map(|r|r.1).sum();
    let p=b.orig_ptr;
    // pieces
    let mut pieces:Vec<(u8,u32,bool,u32,u32)>=vec![]; // byte,w,keep,lit index,x
    let mut x=0;let mut m=0u32;
    for (i,&(c,w)) in runs.iter().enumerate(){
      if w<=L16 {pieces.push((c,w,true,i as u32,x));m+=w}
      else if p>=x&&p<x+w {
        if p>x{pieces.push((c,p-x,false,i as u32,x))}
        pieces.push((c,1,true,i as u32,p));m+=1;
        if p+1<x+w{pieces.push((c,x+w-p-1,false,i as u32,p+1))}
      } else {pieces.push((c,w,false,i as u32,x))}
      x+=w;
    }
    if m>256_000 || runs.len()*100>16*900_000 {continue}
    nb+=1; if nb%every!=0 {continue}
    // abs F starts
    let mut cnt=[0u32;256];let mut thin=[0u32;256];
    for &(c,w,k,_,_) in &pieces{cnt[c as usize]+=w; if k{thin[c as usize]+=w}}
    let st=|c:&[u32;256]|{let mut t=0;c.map(|w|{let s=t;t+=w;s})};
    let fa=st(&cnt);let fz=st(&thin);
    let nn=n as usize;
    // lf[i], inv: ilf[y]=i ; kept[i] -> j or MAX ; z of y
    let mut ilf=vec![0u32;nn];let mut ch=vec![0u8;nn];let mut jof=vec![u32::MAX;nn];
    let mut xof=vec![0u32;m as usize];
    let mut cur=fa; let mut j=0u32; let mut zcur=fz; let mut zofj=vec![0u32;m as usize];
    let mut lab=vec![0u8;m as usize]; let mut litof=vec![0u32;m as usize]; let mut gap=vec![0u32;m as usize]; let mut g=0;
    let mut runstart=vec![false;m as usize+1];
    for &(c,w,k,li,x) in &pieces{
      if !k{g+=1} else {runstart[j as usize]=true}
      for t in 0..w{
        let i=x+t; let y=cur[c as usize]; cur[c as usize]+=1; ilf[y as usize]=i; ch[i as usize]=c;
        if k{jof[i as usize]=j; xof[j as usize]=i; zofj[j as usize]=zcur[c as usize]; zcur[c as usize]+=1; lab[j as usize]=c; litof[j as usize]=li;gap[j as usize]=g; j+=1}
      }
    }
    // for each kept row x (j index): walk back as F position y=xof[x]; i=ilf[y]; until kept -> gives source j0, z=zofj[j0]; word length
    let mu=m as usize;
    let mut phi=vec![0u32;mu]; let mut wlen=vec![0u32;mu]; let mut strip_id=vec![u32::MAX;nn];
    for (pi,&(_,w,k,_,x)) in pieces.iter().enumerate(){ if !k {for t in 0..w{strip_id[(x+t) as usize]=pi as u32}}}
    let mut h=vec![0u64;mu];
    for x in 0..mu{
      let mut y=xof[x]; let mut l=0; let mut hh=0u64;
      loop{ let i=ilf[y as usize]; if jof[i as usize]!=u32::MAX {phi[x]=zofj[jof[i as usize] as usize]; hh=(hh^lab[jof[i as usize] as usize] as u64 ^ 0x100).wrapping_mul(0x9E3779B97F4A7C15);break}
        hh=(hh^strip_id[i as usize] as u64).wrapping_mul(0x9E3779B97F4A7C15).rotate_left(23)^0x55; l+=1; y=i}
      wlen[x]=l; h[x]=hh;
    }
    let mut a=|k:&'static str,v:f64|{*acc.entry(k).or_default()+=v};
    let mut bands=0; let mut atstrip=0; let mut mid=0; let mut midrun=0; let mut inrun=0; let mut gapset=std::collections::BTreeSet::new();
    let mut gapstarts=0; let mut gapbreak=0; let mut blen=0u32; let mut midrows=0u32;
    let mut lastx=0;
    for x in 0..mu{
      let newgap = x==0 || gap[x]!=gap[x-1];
      if newgap{gapstarts+=1}
      let brk= x==0 || phi[x]!=phi[x-1]+1 || h[x]!=h[x-1];
      if newgap&&brk{gapbreak+=1}
      if brk{ bands+=1; if x>0{let s=(x-lastx) as u32; spanhist[(32-s.leading_zeros()).min(11) as usize]+=1;} lastx=x;
        if newgap{atstrip+=1} else {mid+=1; if runstart[x]{midrun+=1}else{inrun+=1}; gapset.insert(gap[x]);}}
      blen+=1;
    }
    let _=blen;
    let mut gl=BTreeMap::new(); for x in 0..mu{*gl.entry(gap[x]).or_insert(0u32)+=1}
    for g in &gapset{midrows+=gl[g]}
    a("blocks",1.); a("m",m as f64); a("lits",runs.len() as f64); a("strips",pieces.iter().filter(|p|!p.2).count() as f64);
    a("xbands",bands as f64); a("xbands at strip",atstrip as f64); a("xbands mid gap at run start",midrun as f64); a("xbands mid gap inside run",inrun as f64);
    a("gaps nonempty",gapstarts as f64); a("gaps with mid breaks",gapset.len() as f64); a("rows in gaps with mid breaks",midrows as f64); a("gap starts that are breaks",gapbreak as f64);
    a("plain rows",wlen.iter().filter(|&&l|l==0).count() as f64); let _=mid;
    // z bands
    let mut inv=vec![0u32;mu]; for x in 0..mu{inv[phi[x] as usize]=x as u32}
    let mut zb=0; for z in 0..mu{ if z==0 || inv[z]!=inv[z-1]+1 || h[inv[z] as usize]!=h[inv[z-1] as usize]{zb+=1}}
    a("zbands",zb as f64);
    let mut distinct=std::collections::HashSet::new(); for x in 0..mu{distinct.insert(h[x]);} a("distinct words",distinct.len() as f64);
    let qm=*thin.iter().max().unwrap(); qmax=qmax.max(qm); a("max queue",qm as f64);
    let al=thin.iter().filter(|&&t|t>0).count(); a("active bytes",al as f64);
    a("bits17",(m<=131072) as u32 as f64); a("bits17 padded",(m+15*al as u32<=131072) as u32 as f64);
    // aaaa hits : Occ
    let mut hits=0u64; for i in 0..nn{ // rows whose rotation begins aaaa: LF chain of same letters: i in C[a]; L[i]=a
      let _=i; }
    // text run lengths: decode cyc text
    let mut y=p; let mut prev=256u32; let mut rl=0u32; 
    for _ in 0..nn{ let i=ilf[y as usize]; let c=ch[i as usize] as u32; if c==prev{rl+=1; if rl==4{hits+=1;rl=0;prev=256; } }else{prev=c;rl=1}; y=i;}
    a("rle quartets approx",hits as f64);
    hist_m.push(m); per.push((bi,m,runs.len(),bands,atstrip,inrun+midrun));
    // literals per gap
  }
  println!("{} candidate blocks",nb);
  let b=acc["blocks"]; for (k,v) in &acc{println!("{k:32} {:12.1}",v/b)}
  hist_m.sort(); println!("m min {} med {} max {}  qmax {}",hist_m[0],hist_m[hist_m.len()/2],hist_m[hist_m.len()-1],qmax);
  let s:u64=spanhist.iter().sum(); print!("x-band span log2:"); for (i,v) in spanhist.iter().enumerate(){print!(" <{}:{:.1}%",1u64<<i,*v as f64*100./s as f64)} println!();
  for q in per.iter().take(6){println!("{:?}",q)}
}
