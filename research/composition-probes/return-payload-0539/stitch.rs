    // A node is four words. The last two are width and flat payload.
    // Each match removes one A position and one B position of equal
    // weight. Its *unmatched* A partner will occupy the surviving B slot.
    // No endpoint exists on a closed component.
    let mut paths = 0;
    for &drop in &drops[..ndrop] {
        let i = 4 * drop as usize;
        let l = a[i];
        let (u,v) = (4*(l as u16 as usize),4*(l>>16) as usize);
        a[u]=(a[u]&65535)|(l&0xffff0000);
        a[v]=(a[v]&0xffff0000)|(l&65535);
        let b = a[i+1];
        if b == 0 { continue; }
        paths += 1;
        let mut j=i;
        let p=tape.stop;
        loop {
            // Each interior strip occurs on exactly one open path,
            // so even the sum of all path sizes is at most ns.
            let next=(a[j+2]>>16) as usize;
            tape.v[tape.stop]=a[j+3] as u8;
            tape.stop+=1;
            if next==0 { break; }
            j=4*next;
        }
        let len=tape.stop-p;
        if len>=super::FLAT_ESC { return None; }
        a[j+3]=((len as u32)<<19)|p as u32;
        let (u,v)=(4*(b as u16 as usize)+1,4*(b>>16) as usize+1);
        let id=(j/4) as u32;
        a[j+1]=b;
        a[u]=(a[u]&65535)|(id<<16);
        a[v]=(a[v]&0xffff0000)|id;
    }
