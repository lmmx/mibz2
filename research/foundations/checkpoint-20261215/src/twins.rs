// Use live gap names g and B-slot names r. Each record holds its mate
// and a copy of the common predecessor. Initially g=r for every gap.
#[inline(always)]
fn twins_link(a:&mut[GNode],g:usize,r:usize,p:usize){
    a[g][0]=((r as u32)<<16)|p as u32;
    a[r][0]=((g as u32)<<16)|p as u32;
}

#[inline(never)]
fn twins_reduce<const SKIP:bool>(a:&mut[GNode],mut x:usize,mut y:usize,mut h:usize,mut left:u32,t:&mut FlatSlice,steps:&mut usize)->Option<(usize,usize,usize)>{
    let mut count=0;
    let mut prev=false;
    let mut k=(a[h][0]>>16)as usize;
    while left!=0{
        let wx=a[x][2];
        let wy=a[y][2];
        let z=wx.min(wy);
        assert!(z>0&&z<=left);
        left-=z;
        count+=1;
        let take=wx<wy;
        let c=if take{x}else{y};
        if !SKIP || prev!=take{twins_link(a,h,k,c);}
        prev=take;
        combine::<false>(a,x,y,c,t)?;
        if take{
            a[y][2]=wy-wx;
            h=x;
            let j=a[x][0];
            x=(j&65535)as usize;
            k=(j>>16)as usize;
        }else{
            let r=a[y][1]as usize;
            let z=a[r][0];
            let v=(z>>16)as usize;
            let q=(z&65535)as usize;
            if wx>wy{
                a[x][2]=wx-wy;
                h=v;k=r;
            }else{
                let j=a[x][0];
                let d=(j>>16)as usize;
                let p=(j&65535)as usize;
                a[y][1]=a[x][1];
                if x!=v{
                    twins_link(a,v,d,q);
                    h=v;k=d;
                }else{h=0;k=0;}
                x=p;
            }
            y=q;
        }
    }
    *steps=count;
    Some((x,y,h))
}

fn twins_release(a:&mut[GNode],x:usize,mut y:usize,h:usize,mut sum:u32)->usize{
    let mut next=h;
    while y!=0{
        let z=a[a[y][1]as usize][0];
        let g=(z>>16)as usize;
        let w=a[y][2];
        assert!(w>0&&w<=sum);
        sum-=w;
        a[y][1]=sum;
        // Keep the mate available for both live and dead names.
        a[y][2]=w|((next as u32)<<16);
        if g==h{y=x;next=0;}else{y=(z&65535)as usize;next=g;}
    }
    assert_eq!(sum,0);
    next
}

// Two names in different address spaces. One is the physical A label,
// the other the physical B label. No mapping P. No slot reached through P.
#[inline(always)]
fn halves(a:&mut[GNode],g:usize,k:usize,p:usize){
    a[g][0]=((k as u32)<<16)|p as u32;
    a[k][1]=((g as u32)<<16)|p as u32;
}

#[inline(never)]
fn halves_reduce<const SKIP:bool>(a:&mut[GNode],mut x:usize,mut y:usize,mut h:usize,mut left:u32,t:&mut FlatSlice,steps:&mut usize)->Option<(usize,usize,usize)>{
    let mut count=0;
    let mut prev=false;
    let mut k=(a[h][0]>>16)as usize;
    while left!=0{
        let wx=a[x][2];
        let wy=a[y][2];
        let z=wx.min(wy);
        assert!(z>0&&z<=left);
        left-=z;
        count+=1;
        let take=wx<wy;
        let c=if take{x}else{y};
        if !SKIP || take!=prev{halves(a,h,k,c);}
        prev=take;
        combine::<false>(a,x,y,c,t)?;
        if take{
            a[y][2]=wy-wx;
            h=x;
            let j=a[x][0];
            x=(j&65535)as usize;
            k=(j>>16)as usize;
        }else{
            let tval=a[y][1];
            let v=(tval>>16)as usize;
            let q=(tval&65535)as usize;
            if wx>wy{
                a[x][2]=wx-wy;
                h=v;k=y;
            }else{
                let j=a[x][0];
                let d=(j>>16)as usize;
                let p=(j&65535)as usize;
                halves(a,v,d,q);
                h=v;k=d;
                if x!=y{
                    let bx=a[x][1];
                    let b=(bx>>16)as usize;
                    a[y][1]=bx;
                    a[b][0]=((y as u32)<<16)|(bx&65535);
                    if d==x{k=y}
                }
                if x==v{h=0;k=0;}
                x=p;
            }
            y=q;
        }
    }
    *steps=count;
    Some((x,y,h))
}

fn halves_release(a:&mut[GNode],x:usize,mut y:usize,h:usize,mut sum:u32)->usize{
    let mut next=h;
    while y!=0{
        let z=a[y][1];
        let g=(z>>16)as usize;
        let w=a[y][2];
        assert!(w>0&&w<=sum);
        sum-=w;
        a[y][1]=sum;
        a[y][0]=(next as u32)<<16;
        if g==h{y=x;next=0;}else{y=(z&65535)as usize;next=g;}
    }
    assert_eq!(sum,0);
    next
}

