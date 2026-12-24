use crate::a::bits::Bits;
use crate::a::huff::{CNT_SH, GROUP, LUT_BITS};
use crate::auto::{Code, St};
use crate::Block;

fn bits_at(d: &[u8], p: usize, n: u32) -> u32 {
    let mut b = Bits::at(d, p as u64);
    b.peek(n)
}

pub fn run(name: &str, blocks: &[Block]) {
    let mut hist = [0usize; 64];
    let mut tot_states_w = 0f64;
    let mut w = 0f64;
    let mut dropped = 0f64;
    let mut run_len = 0usize;
    let mut runs = 0usize;
    // [bytes 1..=5][lookups 1..=6]: cells, trap, slow, short
    let mut c = [[[0usize; 5]; 7]; 6];
    let (mut syms, mut bits) = (0usize, 0usize);
    for b in blocks.iter().step_by(4) {
        let codes: Vec<Option<(Code, Vec<St>)>> = b.tables.iter().map(|t| {
            (t.alpha > 0).then(|| {
                let c = Code::of(t);
                let s = c.states();
                hist[s.len().min(63)] += 1;
                let d: f64 = s.iter().skip(15).map(|x| x.1).sum();
                dropped += d;
                tot_states_w += s.len() as f64;
                w += 1.0;
                if std::env::var_os("SHOW").is_some() && hist.iter().sum::<usize>() % 40 == 1 {
                    println!("{:?}", c.iv.iter().map(|x| x.1).collect::<Vec<_>>());
                    println!("{}", s.iter().map(|x| format!("{:?}:{:.4}", x.0, x.1)).collect::<Vec<_>>().join(" "));
                }
                (c, s.into_iter().take(15).map(|x| x.0).collect())
            })
        }).collect();
        let mut p = b.r0.pos * 8 - b.r0.live as usize;
        'block: for &(g, n) in &b.runs {
            let t = &b.tables[g as usize];
            let (code, keep) = codes[g as usize].as_ref().unwrap();
            let target = n as usize * GROUP;
            runs += 1;
            run_len += target;
            // true starts
            let mut starts = vec![p];
            let mut br = Bits::at(&b.data, p as u64);
            let mut end = false;
            for _ in 0..target {
                match t.decode_slow(&mut br) {
                    Ok(s) => { starts.push(br.bit_pos() as usize); if s == t.eob { end = true; break; } }
                    Err(_) => break 'block,
                }
            }
            let last = *starts.last().unwrap();
            syms += starts.len() - 1;
            bits += last - p;
            // the state at each byte boundary after p
            let first = p / 8 * 8;
            let mut st = vec![St::Rest((p - first) as u8)];
            let mut at = first;
            while at + 8 <= last {
                let mut s = *st.last().unwrap();
                for i in 0..8 { s = code.step(s, bits_at(&b.data, at + i, 1)); }
                st.push(s);
                at += 8;
            }
            let off = |k: usize| -> Option<usize> {
                match st[k] { St::Rest(r) => Some(first + 8 * k + r as usize), St::Mid(d, _) => Some(first + 8 * k - d as usize), St::Trap => None }
            };
            for nb in 1..=5usize { for nl in 1..=6usize {
                let mut k = 0;
                while k + nb < st.len() {
                    let (Some(a), Some(z)) = (off(k), off(k + nb)) else { break };
                    if a > last { break; } if starts.binary_search(&a).is_err() { panic!("not a start a {a} p {p} last {last} k {k} st {:?} iv {:?} minlen {} limit {:?}", &st[..=k.min(4)], code.iv, t.min_len, t.limit); }
                    let done = starts.binary_search(&a).unwrap();
                    if starts.len() - 1 - done < 3 * nl { break; }
                    let e = &mut c[nb][nl];
                    e[0] += 1;
                    let trapped = st[k + 1..=k + nb].iter().any(|s| !keep.contains(s));
                    // walk
                    let mut q = a; let mut slow = false; let mut cnt = 0;
                    for _ in 0..nl {
                        if q >= z { break; }
                        let v = z - q;
                        let mut x = bits_at(&b.data, q, LUT_BITS);
                        if v < 10 { x |= (1 << (10 - v)) - 1; }
                        let en = t.lut[x as usize];
                        if en >> CNT_SH == 0 { slow = true; break; }
                        q += (en & 15) as usize; cnt += en >> CNT_SH;
                    }
                    if !slow && q > z { e[4] += 1; }
                    if trapped { e[1] += 1; } else if slow { e[2] += 1; } else if q != z { e[3] += 1; }
                    let _ = cnt;
                    k += nb;
                }
            }}
            p = last;
            if end { break; }
        }
    }
    println!("{name}: {} blocks sampled, syms {syms}, bits/sym {:.3}, syms/run {:.0}, mean states {:.1}, mass past 15 states {:.4}", blocks.len().div_ceil(4), bits as f64 / syms as f64, run_len as f64 / runs as f64, tot_states_w / w, dropped / w);
    println!("states hist {:?}", hist.iter().enumerate().filter(|x| *x.1 > 0).collect::<Vec<_>>());
    println!("bytes lookups cells trap% slow% short% over% bad%");
    for nb in 1..=5 { for nl in 1..=6 {
        let e = c[nb][nl]; let n = e[0].max(1) as f64;
        let f = |x: usize| 100.0 * x as f64 / n;
        println!("{nb} {nl} {} {:.2} {:.2} {:.2} {:.3} {:.2}", e[0], f(e[1]), f(e[2]), f(e[3]), f(e[4]), f(e[1] + e[2] + e[3]));
    }}
}
