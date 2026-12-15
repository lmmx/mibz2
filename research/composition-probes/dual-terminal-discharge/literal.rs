        if l&t&SOLVED!=0 {
            let top=t+(v-w);
            let dst=l-SOLVED+(u-w);
            let loc=(u64::from(top & !SOLVED)<<33)|(u64::from(w-1)<<18)|u64::from(dst);
            if wx|wy==0 {
                // No body. The queue label itself is the dictionary id.
                FREE_LITERAL
            }else{
                let labels=u64::from(wx)|(u64::from(wy)<<32);
                PAID_BODY
            }
            a[x][2]=u-w;
            a[y][2]=v-w;
            x=if u==w{px}else{x};
            y=if v==w{py}else{y};
            continue;
        }
        let word=tape.put(wx,wy);
