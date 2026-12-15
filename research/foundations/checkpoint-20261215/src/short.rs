// Exact tape, with alternative handling of identity words. For short
// operands a speculative write touches only the unused tail. Either
// commit both operands, or retain the old nonempty handle unchanged.
impl FlatSlice<'_>{
    #[inline(always)]
    fn likely<const STYLE:u8>(&mut self,x:u32,y:u32)->u32{
        if STYLE==0{return self.put(x,y)}
        let empty=(x==0)|(y==0);
        if (STYLE==1||STYLE==4)&&empty{return x|y}
        let m=(x>>19)as usize;
        let n=(y>>19)as usize;
        let p=self.stop;
        let len=m+n;
        let fast=if STYLE==4{(m|n)<16 && p+32<=self.limit}else{(m|n)<16 && p+len<=self.limit};
        if !fast{return self.put(x,y)}
        let a=(x&FLAT_MASK)as usize;
        let b=(y&FLAT_MASK)as usize;
        let u:[u8;16]=self.v[a..a+16].try_into().unwrap();
        let v:[u8;16]=self.v[b..b+16].try_into().unwrap();
        self.v[p..p+16].copy_from_slice(&u);
        self.v[p+m..p+m+16].copy_from_slice(&v);
        let code=((len as u32)<<19)|(p as u32);
        if STYLE==2{
            self.stop=if empty{p}else{p+len};
            if empty{x|y}else{code}
        }else{
            self.stop=p+len;
            if STYLE==3&&len==0{0}else{code}
        }
    }
}

// Direct, packed list replacement. The next pointer of a tail is
// irrelevant until it becomes an interior node or placement starts.
impl<'a,'b> FlatSliceElim<'a,'b,Narrow>{
    #[inline(always)]
    fn lift(&mut self,i:u32,at:u32,side:usize)->u32{
        let p=Narrow::prev(self.a,i,side);
        let next=Narrow::next(self.a,at,side);
        self.a[4*i as usize+side]=(next<<16)|at;
        Narrow::set_next(self.a,at,side,i);
        if p!=at{
            Narrow::set_prev(self.a,next,side,i);
            p
        }else{i}
    }
    #[inline(always)]
    fn merge(&mut self,x:u32,y:u32)->(u32,u32){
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
    fn speed<const STYLE:u8,const PACK:bool,const CARRY:bool>(&mut self,left:&mut u32,steps:&mut usize){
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
            let w=if x==y{0}else{self.tape.likely::<STYLE>(self.word(x),self.word(y))};
            if self.tape.failed{return}
            let m=if wx<=wy{x}else{y};
            self.set_word(m,w);
            if CARRY{self.set_width(m,z);}
            if wx<wy{
                x=if PACK{self.lift(x,y,0)}else{self.shift_tail::<true>(x,y,0)};
                wy-=wx;
                if !CARRY{self.set_width(y,wy);}
                wx=self.width(x);
            }else if wx>wy{
                y=if PACK{self.lift(y,x,1)}else{self.shift_tail::<true>(y,x,1)};
                wx-=wy;
                if !CARRY{self.set_width(x,wx);}
                wy=self.width(y);
            }else{
                (x,y)=if PACK{self.merge(x,y)}else{self.equal_x::<true>(x,y)};
                wx=self.width(x);
                wy=self.width(y);
            }
        }
        Narrow::set_next(self.a,x,0,0);
        Narrow::set_next(self.a,y,1,0);
        Narrow::set_prev(self.a,0,0,x);
        Narrow::set_prev(self.a,0,1,y);
        if CARRY{
            self.set_width(x,wx);
            self.set_width(y,wy);
        }
        *left=n;
        *steps=s;
    }
}

