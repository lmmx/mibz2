// Inside the stock FlatSliceElim. Same arena, same FlatSlice, same output.
impl<'a,'b,L:Links> FlatSliceElim<'a,'b,L>{
    #[inline(always)]
    fn shift_tail<const LATE:bool>(&mut self,i:u32,at:u32,side:usize)->u32{
        if !LATE{
            self.pop_tail(i,side);
            self.insert(at,i,side);
            return L::prev(self.a,0,side)
        }
        let p=L::prev(self.a,i,side);
        if p==at {return i;}
        self.insert(at,i,side);
        p
    }
    #[inline(always)]
    fn equal_x<const LATE:bool>(&mut self,x:u32,y:u32)->(u32,u32){
        if !LATE{
            self.pop_tail(x,0);
            if x!=y{
                self.insert(y,x,0);
                self.cut(y,0);
            }
            self.pop_tail(y,1);
            return (L::prev(self.a,0,0),L::prev(self.a,0,1))
        }
        let mut p=L::prev(self.a,x,0);
        let q=L::prev(self.a,y,1);
        if x!=y{
            let before=L::prev(self.a,y,0);
            L::set_next(self.a,before,0,x);
            L::set_prev(self.a,x,0,before);
            if p==y{p=x;}
            else{
                let after=L::next(self.a,y,0);
                L::set_prev(self.a,after,0,x);
                L::set_next(self.a,x,0,after);
            }
        }
        (p,q)
    }

    #[inline(never)]
    fn group<const LATE:bool,const CARRY:bool,const ZERO:bool>(&mut self,left:&mut u32,steps:&mut usize){
        let mut x=L::prev(self.a,0,0);
        let mut y=L::prev(self.a,0,1);
        let mut wx=self.width(x);
        let mut wy=self.width(y);
        let mut n=*left;
        let mut s=0;
        while n!=0{
            if wx<wy{
                let winner=self.word(y);
                loop{
                    assert!(wx>0&&wx<=n);
                    n-=wx;
                    s+=1;
                    if !ZERO||winner!=0{
                        let w=self.tape.put(self.word(x),winner);
                        if self.tape.failed{return}
                        self.set_word(x,w);
                    }
                    x=self.shift_tail::<LATE>(x,y,0);
                    wy-=wx;
                    if !CARRY{self.set_width(y,wy);}
                    wx=self.width(x);
                    if n==0||wx>=wy{break}
                }
                if CARRY{self.set_width(y,wy);}
            }else if wx>wy{
                let winner=self.word(x);
                loop{
                    assert!(wy>0&&wy<=n);
                    n-=wy;
                    s+=1;
                    if !ZERO||winner!=0{
                        let w=self.tape.put(winner,self.word(y));
                        if self.tape.failed{return}
                        self.set_word(y,w);
                    }
                    y=self.shift_tail::<LATE>(y,x,1);
                    wx-=wy;
                    if !CARRY{self.set_width(x,wx);}
                    wy=self.width(y);
                    if n==0||wx<=wy{break}
                }
                if CARRY{self.set_width(x,wx);}
            }else{
                assert!(wx>0&&wx<=n);
                n-=wx;
                s+=1;
                if x!=y{
                    let w=self.tape.put(self.word(x),self.word(y));
                    if self.tape.failed{return}
                    self.set_word(x,w);
                }
                (x,y)=self.equal_x::<LATE>(x,y);
                wx=self.width(x);
                wy=self.width(y);
            }
        }
        if LATE{
            L::set_next(self.a,x,0,0);
            L::set_next(self.a,y,1,0);
            L::set_prev(self.a,0,0,x);
            L::set_prev(self.a,0,1,y);
        }
        *left=n;
        *steps=s;
    }

    #[inline(never)]
    fn simple<const LATE:bool,const CARRY:bool>(&mut self,left:&mut u32,steps:&mut usize){
        let mut x=L::prev(self.a,0,0);
        let mut y=L::prev(self.a,0,1);
        let mut wx=self.width(x);
        let mut wy=self.width(y);
        let mut n=*left;
        let mut s=0;
        while n!=0{
            let z=wx.min(wy);
            assert!(z>0&&z<=n);
            n-=z;
            s+=1;
            let w=if x==y{0}else{self.tape.put(self.word(x),self.word(y))};
            if self.tape.failed{return}
            if wx<wy{
                self.set_word(x,w);
                if CARRY{self.set_width(x,wx);}
                x=self.shift_tail::<LATE>(x,y,0);
                wy-=wx;
                if !CARRY{self.set_width(y,wy);}
                wx=self.width(x);
            }else if wx>wy{
                self.set_word(y,w);
                if CARRY{self.set_width(y,wy);}
                y=self.shift_tail::<LATE>(y,x,1);
                wx-=wy;
                if !CARRY{self.set_width(x,wx);}
                wy=self.width(y);
            }else{
                self.set_word(x,w);
                if CARRY{self.set_width(x,wx);}
                (x,y)=self.equal_x::<LATE>(x,y);
                wx=self.width(x);
                wy=self.width(y);
            }
        }
        if LATE{
            L::set_next(self.a,x,0,0);
            L::set_next(self.a,y,1,0);
            L::set_prev(self.a,0,0,x);
            L::set_prev(self.a,0,1,y);
        }
        if CARRY{
            self.set_width(x,wx);
            self.set_width(y,wy);
        }
        *left=n;
        *steps=s;
    }
}

