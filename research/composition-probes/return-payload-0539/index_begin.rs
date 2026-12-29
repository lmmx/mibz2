    let mut first_a=1usize;
    let mut first_b=0usize;
    let mut ta=ns as u32;
    let (mut na,mut nb,mut pb)=(0u32,0u32,0u32);
    macro_rules! bottom{
        ($val:expr)=>{{
            let id=$val;
            if pb==0 {first_b=id as usize;}
            a[4*id as usize+2]|=pb<<16;
            pb=id;
        }};
    }
    macro_rules! slot{
        ($w:expr,$pa:expr,$pb:expr)=>{{
            last+=1;
            *row_mut::<4>(a,last as usize)=[last,last|(($w)<<16),($pa)|(($pb)<<16),0];
        }};
    }
