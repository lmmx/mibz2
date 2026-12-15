            let terminal=t>=SOLVED;
            let real=if terminal {0}else{t};
            let prev=if u==v || terminal{(real&LOW) as usize}else{y};
            let after=(real>>16) as usize;
            a[after][0]=(a[after][0]&!LOW)|x as u32;
            a[prev][0]=(a[prev][0]&LOW)|(x as u32)<<16;
            // When prev == y on a strict real split, its old predecessor
            // is t.low. At a tie the previous neighbour keeps *its* low.
            a[x][0]=if terminal {t+rest}else{(t&!LOW)|prev as u32};
            x=if px==y{x}else{px};
