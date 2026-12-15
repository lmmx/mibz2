// An eager-list specialization for the narrow case. No new allocation.
// A's nonterminal sequence has consecutive ids. Its terminal prefix goes
// after that sequence in memory. Each B link pair is committed once its
// successor is available, starting with B's terminal prefix.
fn ordered_lists(raw:&[u32], order:&[u32], n:u32, arena:&mut[u32], most:usize)->(u32,u32){
    let (a,ids)=arena.split_at_mut(4*most);
    let (mut t,mut prev,mut y,mut start,mut widest)=(0usize,0u32,0usize,0,0);
    macro_rules! node {
        ($w:expr,$word:expr) => {{
            t+=1;
            let w=$w;
            widest=widest.max(w);
            let here=4*t;
            let data=[((t as u32+1)<<16)|(t as u32-1),0,w,$word];
            a[here..here+4].copy_from_slice(&data);
        }};
    }
    macro_rules! bottom {
        ($b:expr) => {{
            let b=$b;
            a[4*y+1]=((b as u32)<<16)|prev;
            prev=y as u32;
            y=b;
        }};
    }
    for(i,sw) in raw.chunks_exact(3).enumerate(){
        let s=Strip::unpack(sw);
        if start<s.from{
            node!(s.from-start,0);
            bottom!(t);
        }
        node!(s.width,flat_atom(s.byte));
        ids[i]=t as u32;
        start=s.from+s.width;
    }
    if start<n{
        node!(n-start,0);
        bottom!(t);
    }
    let x=t;
    start=0;
    for &j in order{
        let i=j as usize;
        let s=Strip::unpack(&raw[3*i..3*i+3]);
        if start<s.to{
            node!(s.to-start,0);
            bottom!(t);
        }
        bottom!(ids[i] as usize);
        start=s.to+s.width;
    }
    if start<n{
        node!(n-start,0);
        bottom!(t);
    }
    a[4*y+1]=prev;
    a[1]|=y as u32;
    a[4*x]&=65535;
    let mut first=1;
    if x<t{
        a[4*(x+1)]&=0xffff0000;
        a[4*t]=(a[4*t]&65535)|(1<<16);
        a[4]|=t as u32;
        first=x+1;
    }
    a[0]=((first as u32)<<16)|x as u32;
    a[2]=0;
    a[3]=0;
    ((t+1)as u32,widest)
}

impl FlatSlice<'_>{
    // Copy a short pair even if an operand is empty. Fall back to the
    // usual path for a long operand or at the end of the scratch region.
    #[inline(always)]
    fn put_short(&mut self,x:u32,y:u32)->u32{
        let m=(x>>19)as usize;
        let n=(y>>19)as usize;
        let p=self.stop;
        let len=m+n;
        if (m|n)>=INLINE||p+len>self.limit{return self.put(x,y)}
        let a=(x&FLAT_MASK)as usize;
        let b=(y&FLAT_MASK)as usize;
        let u:[u8;INLINE]=self.v[a..a+INLINE].try_into().unwrap();
        let v:[u8;INLINE]=self.v[b..b+INLINE].try_into().unwrap();
        self.v[p..p+INLINE].copy_from_slice(&u);
        self.v[p+m..p+m+INLINE].copy_from_slice(&v);
        self.stop=p+len;
        if len==0{0}else{((len as u32)<<19)|(p as u32)}
    }
}

impl<L: Links> FlatSliceElim<'_, '_, L>{
    // Only a tail can have a stale next. Since the target is not the
    // tail, its next is exact. Moving an adjacent tail leaves it last.
    #[inline(always)]
    fn shift_narrow(&mut self,i:u32,at:u32,side:usize)->u32{
        let p=Narrow::prev(self.a,i,side);
        let next=Narrow::next(self.a,at,side);
        self.a[4*i as usize+side]=(next<<16)|at;
        Narrow::set_next(self.a,at,side,i);
        if p!=at{
            Narrow::set_prev(self.a,next,side,i);
            p
        }else{i}
    }

    // At equality A loses its last occurrence of x and y becomes x.
    // B loses its last y. No insertion followed by deletion is needed.
    #[inline(always)]
    fn merge_narrow(&mut self,x:u32,y:u32)->(u32,u32){
        let p=Narrow::prev(self.a,x,0);
        let q=Narrow::prev(self.a,y,1);
        if x==y{return(p,q)}
        let ay=self.a[y as usize*4];
        let b=ay&65535;
        let d=ay>>16;
        self.a[x as usize*4]=ay;
        Narrow::set_next(self.a,b,0,x);
        if p==y{(x,q)}else{Narrow::set_prev(self.a,d,0,x);(p,q)}
    }

    #[inline(never)]
    fn ordered_reduce(&mut self,left:&mut u32,steps:&mut usize){
        debug_assert_eq!(L::STRIDE,Narrow::STRIDE);
        let mut x=Narrow::prev(self.a,0,0);
        let mut y=Narrow::prev(self.a,0,1);
        let mut wx=self.width(x);
        let mut wy=self.width(y);
        let mut n=*left;
        let mut s=0;
        while n!=0{
            let z=wx.min(wy);
            assert!(z>0&&z<=n);
            n-=z;
            s+=1;
            let w=if x==y{0}else{self.tape.put_short(self.word(x),self.word(y))};
            if self.tape.failed{return}
            let m=if wx<=wy{x}else{y};
            self.set_word(m,w);
            self.set_width(m,z);
            if wx<wy{
                x=self.shift_narrow(x,y,0);
                wy-=wx;
                wx=self.width(x);
            }else if wx>wy{
                y=self.shift_narrow(y,x,1);
                wx-=wy;
                wy=self.width(y);
            }else{
                (x,y)=self.merge_narrow(x,y);
                wx=self.width(x);
                wy=self.width(y);
            }
        }
        Narrow::set_next(self.a,x,0,0);
        Narrow::set_next(self.a,y,1,0);
        Narrow::set_prev(self.a,0,0,x);
        Narrow::set_prev(self.a,0,1,y);
        self.set_width(x,wx);
        self.set_width(y,wy);
        *left=n;
        *steps=s;
    }
}

