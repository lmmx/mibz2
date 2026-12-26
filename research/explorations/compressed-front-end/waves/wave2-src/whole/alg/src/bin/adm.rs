use cfe::bz::{blocks, runs};
fn main() {
    for (f, sc) in [("text", 0), ("cargo", 0), ("rustc", 0)] {
        let _ = sc;
        let d = std::fs::read(format!("/home/user/mibz2/corpora/other/{f}.bz2")).unwrap();
        let (mut nb, mut band, mut refused, mut scanned) = (0, 0, 0, 0u64);
        for (i, b) in blocks(&d).iter().enumerate() {
            let r = runs(b); let n: u64 = r.iter().map(|x| x.1 as u64).sum();
            let recs: u64 = r.iter().map(|x| x.1.div_ceil(127) as u64).sum();
            if b.syms.len() as f64 > 0.75 * 900000.0 { continue }
            nb += 1;
            if recs * 10 < n || recs * 100 >= 21 * n { continue }
            band += 1;
            let (mut m, mut at) = (0u64, 0u64); let mut no = false;
            for x in &r { at += 1; if x.1 <= 16 { m += x.1 as u64; } if m > 243_000.min(27 * n / 100) { no = true; break } }
            if no { refused += 1; scanned += at; }
            if f == "text" && i == 11 { println!("text 11: scanned {at} of {} runs, refused {no}", r.len()); }
        }
        println!("{f}: {nb} blocks on the run route, {band} in the band, {refused} refused by the cap after {} runs a refused block", scanned / (refused as u64).max(1));
    }
}
