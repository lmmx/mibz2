        if l&t&SOLVED!=0 {
            let top=t+(v-w);
            let dst=l-SOLVED+(u-w);
            // 31 bits of top, 18 of destination and 15 of width minus
            // one leave a full word for each incoming tape handle.
            let loc=(u64::from(top & !SOLVED)<<33)|(u64::from(w-1)<<18)|u64::from(dst);
            let labels=u64::from(wx)|(u64::from(wy)<<32);
            bands.extend_from_slice(&[Band(loc),Band(labels)]);
            a[x][2]=u-w;
            a[y][2]=v-w;
            x=if u==w{px}else{x};
            y=if v==w{py}else{y};
            continue;
        }
        let word=tape.put(wx,wy);
