        while at_x < ns && strips_raw[3*at_x]<end { at_x+=1; }
        let end_x=end+entry[3];
        let left=at_x;
        while at_x < ns && strips_raw[3*at_x]<end_x { at_x+=1; }
        let first=left<at_x && strips_raw[3*left]==end;
        let last_end=at_x!=0 && strips_raw[3*at_x-3]+(strips_raw[3*at_x-1]>>8)==end_x;
        if first && last_end && left+1==at_x {
            if ndrop==spare { return None; }
            let domain=left+1;
            a[4*domain+2] |= id << 16;
            drops[ndrop]=domain as u32;
            ndrop+=1;
            removed+=entry[3];
        } else {
            append!(pb, pp, 1, id);
            if first {
                if ndrop==spare { return None; }
                spare-=1;
                drops[spare]=(id<<16)|(left as u32+1);
            }
            if last_end {
                if ndrop==spare { return None; }
                spare-=1;
                drops[spare]=(id<<16)|(at_x as u32)|32768;
            }
        }
