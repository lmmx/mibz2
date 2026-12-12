#![forbid(unsafe_code)]
#![allow(dead_code)]
mod lap;
use mibz2::{Kernels, Snapshots};
fn main() {
    let mut table = Snapshots::default();
    let k = Kernels::detect();
    let mut n = 0;
    let mut cells = 0;
    let mut sizes = [0; 9];
    let mut ss = [0; 9];
    let mut ids = 0;
    let mut raw = 0;
    let mut bytes = 0;
    let mut counts = 0;
    let mut mx = 0;
    let mut md = 0;
    let mut maxw = 0;
    let mut mxid = 0;
    let mut miss = 0;
    let mut longest = 0;
    let mut refs = 0;
    let mut huge = 0;
    let mut wide = 0;
    let mut cmd = 0;
    lap::scan(
        &std::fs::read(std::env::args().nth(1).unwrap()).unwrap(),
        |b| {
            if let Some((_, s)) = table.read(b, k) {
                n += 1;
                let mut full = 0;
                for j in 0..s.lens.len() {
                    let l = s.lookup(j).len();
                    mx = mx.max(l);
                    full += l;
                    if l > 4095 {
                        huge += 1;
                    }
                }
                md = md.max(full);
                cells += s.lens.len();
                mxid = mxid.max(s.lens.len());
                raw += s.raw.len();
                ids += s.ids.len();
                bytes += s.n;
                counts += full;
                let mut i = 0;
                let mut run = 0;
                while i < s.ids.len() {
                    let x = s.ids[i];
                    let p = usize::from(x >= 256);
                    if p == 1 {
                        maxw = maxw.max(s.lookup(x as usize).len());
                        wide += usize::from(s.lookup(x as usize).len() > 4095);
                        refs += 1;
                    }
                    i += p;
                    let mut j = 0;
                    while j < 8 && i < s.ids.len() && s.ids[i] < 256 {
                        i += 1;
                        j += 1;
                    }
                    if p == 1 {
                        run = 0;
                        ss[j] += 1;
                    }
                    run += j;
                    longest = longest.max(run);
                    sizes[j] += 1;
                    cmd += 1;
                }
            } else {
                miss += 1;
            }
        },
        |_| {},
    );
    println!("blocks {n} missed {miss} ids {ids} expanded {bytes} dict {cells} max_ids {mxid} raw {raw} all_words {counts} max_pool {md} max_len {mx} max_used {maxw} huge {huge} long_calls {wide} max_literals {longest} bound {cmd} calls {refs}");
    println!("all {sizes:?} named {ss:?}");
}
