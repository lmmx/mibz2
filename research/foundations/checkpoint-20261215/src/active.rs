// All variants use actual word handles and retain the existing sealer.
#[inline(always)]
fn combine<const FLIP:bool>(a:&mut[GNode],x:usize,y:usize,short:usize,t:&mut FlatSlice)->Option<()>{
    if x!=y{
        let l=a[x][3];
        let r=a[y][3];
        a[short][3]=if FLIP{t.put(r,l)}else{t.put(l,r)};
        if t.failed{return None}
    }
    Some(())
}

#[inline(always)]
fn remove(a:&mut[GNode],x:usize,y:usize,v:usize)->usize{
    let u=(a[x][1]&65535)as usize;
    pair(a,v,u);
    if x!=y{
        let b=(a[x][1]>>16)as usize;
        pair(a,b,y)
    }
    if x==v{0}else{v}
}

// Keep the current effective widths. On a change of direction the old
// winner either moves with this width, is retained at equality or dies.
#[inline(never)]
fn tail_regs<const SKIP:bool>(a:&mut[GNode],mut x:usize,mut y:usize,mut h:usize,mut left:u32,t:&mut FlatSlice,steps:&mut usize)->Option<(usize,usize,usize)>{
    let(mut wx,mut wy)=(a[x][2],a[y][2]);
    let mut taken=0;
    let mut was_a=false;
    while left!=0{
        let z=wx.min(wy);
        assert!(z>0&&z<=left);
        taken+=1;
        left-=z;
        let u=wx<wy;
        let c=if u{x}else{y};
        if !SKIP||u!=was_a{a[h][0]=c as u32}
        if u!=was_a{a[c][2]=z}
        was_a=u;
        combine::<false>(a,x,y,c,t)?;
        if u{
            wy-=wx;
            h=x;
            x=a[x][0]as usize;
            wx=a[x][2];
        }else{
            let v=(a[y][1]>>16)as usize;
            let q=a[v][0]as usize;
            if wx>wy{
                wx-=wy;
                h=v;
            }else{
                let p=a[x][0]as usize;
                h=remove(a,x,y,v);
                x=p;
                wx=a[x][2];
            }
            y=q;
            wy=a[y][2];
        }
    }
    if x!=0 {a[x][2]=wx;}
    if y!=0 {a[y][2]=wy;}
    *steps=taken;
    Some((x,y,h))
}

#[inline(never)]
fn threaded<const FLIP:bool,const CARRY:bool>(a:&mut[GNode],mut x:usize,mut y:usize,mut h:usize,mut left:u32,t:&mut FlatSlice,steps:&mut usize)->Option<(usize,usize,usize)>{
    let(mut wx,mut wy)=(a[x][2],a[y][2]);
    let mut taken=0;
    // Enter with the B side already closed.
    while left!=0{
        while wx>=wy{
            assert!(wy>0&&wy<=left);
            taken+=1;
            left-=wy;
            let v=(a[y][1]>>16)as usize;
            let q=a[v][0]as usize;
            if !CARRY||a[x][3]!=0{combine::<FLIP>(a,x,y,y,t)?;}
            if wx>wy{
                wx-=wy;
                if !CARRY{a[x][2]=wx;}
                h=v;
            }else{
                let p=a[x][0]as usize;
                h=remove(a,x,y,v);
                x=p;
                wx=a[x][2];
            }
            y=q;
            wy=a[y][2];
            if left==0{break}
        }
        if left==0{break}
        a[h][0]=x as u32;
        if CARRY{a[x][2]=wx;}
        while wx<wy{
            assert!(wx>0&&wx<=left);
            taken+=1;
            left-=wx;
            if !CARRY||a[y][3]!=0{combine::<FLIP>(a,x,y,x,t)?;}
            wy-=wx;
            if !CARRY{a[y][2]=wy;}
            h=x;
            x=a[x][0]as usize;
            wx=a[x][2];
            if left==0{break}
        }
        if left==0{break}
        a[h][0]=y as u32;
        if CARRY{a[y][2]=wy;}
    }
    if CARRY && x!=0 {a[x][2]=wx;}
    if CARRY && y!=0 {a[y][2]=wy;}
    *steps=taken;
    Some((x,y,h))
}

// In flipped coordinates actual B has direct J slots and the original A
// successor is recovered by the other half of the gap pairing.
fn direct_bottom(a:&mut[GNode],mut x:usize,y:usize,h:usize,mut sum:u32)->usize{
    let mut next=if h==0{0}else{a[h][1]&65535};
    while x!=0{
        let w=a[x][2];
        assert!(w>0&&w<=sum);
        sum-=w;
        let after=a[x][1]&65535;
        let p=a[x][0]&65535;
        a[x][1]=sum;
        a[x][0]=next<<16;
        if x==h{x=y;next=0;}else{x=p as usize;next=after;}
    }
    assert_eq!(sum,0);
    next as usize
}

