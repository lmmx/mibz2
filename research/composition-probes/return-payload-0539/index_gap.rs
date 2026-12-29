    macro_rules! g_only{
        ($width:expr)=>{{
            slot!($width,after,nb);
            nb=last;
            if after==0 {first_a=last as usize;}
            if after as usize==ns{ta=last;}
            else{a[4*(after+1) as usize+2]^=after^last;}
        }};
    }
    macro_rules! i_only{
        ($width:expr)=>{{
            slot!($width,na,0);
            na=last;
            bottom!(last);
        }};
    }
    macro_rules! common{
        ($width:expr,$possible:expr)=>{{
            let w=$width;
            removed+=w;
            if $possible && na!=0 && na==nb{
                let v=&mut a[4*na as usize+1];
                if (*v>>16)+w>super::CERTIFIED_WIDTH{return None;}
                *v+=w<<16;
            }else{
                slot!(w,na,nb);
                na=last;
                nb=last;
            }
        }};
    }
