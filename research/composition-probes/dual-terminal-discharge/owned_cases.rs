    // This set specifically enters the guarded flat path and deliberately
    // gives it both bad CRCs and exact CRC replays. A final invalid primary
    // on every input exercises the public refusal path.
    for i in 0..40{
        b.syms.clear();
        b.max_len=900_000;
        b.seq_to_unseq=std::array::from_fn(|i|i as u8);
        let mut n=0;
        let mut emit=|symbol:u8,mut width:usize|{
            n+=width;
            b.syms.bytes.push(symbol);
            while width>1{
                b.syms.bytes.push((width&1) as u8);
                width>>=1;
            }
        };
        for j in 0..680 {
            emit(2+(rnd()%63) as u8,450+rnd()%150);
            for _ in 0..[7,9,12,14][i%4]{
                emit(if j%11==0{2}else{2+(rnd()%63) as u8},8+rnd()%9);
            }
        }
        for p in [0, n/2,n-1,n]{
            b.orig_ptr=p as u32;
            pair(&b);
        }
    }
