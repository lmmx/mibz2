        if l&t&SOLVED!=0 {
            let top=t+(v-w);
            let dst=l-SOLVED+(u-w);
            // Emit this span in discovery order. Neither side of the
            // retired part can participate in a future list operation.
            bands.push(Band(((top as u64)<<32)|dst as u64));
            bands.push(Band(((w as u64)<<32)|word as u64));
            a[x][2]=u-w;
            a[y][2]=v-w;
            x=if u==w{px}else{x};
            y=if v==w{py}else{y};
            continue;
        }
