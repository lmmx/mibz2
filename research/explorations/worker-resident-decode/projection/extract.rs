// extract FILE OUTDIR N...: block N of FILE as a one-block stream (header, the block's bits
// byte-aligned, zero padding; no end marker): enough for a reader of its first block
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let spans: Vec<_> = mibz2::scan(&data).map(|r| r.unwrap()).collect();
    for n in &a[3..] {
        let n: usize = n.parse().unwrap();
        let s = &spans[n];
        let mut out = vec![b'B', b'Z', b'h', b'0' + s.level as u8];
        let (mut acc, mut k) = (0u8, 0);
        for bit in s.start_bit..s.end_bit {
            let b = (data[(bit / 8) as usize] >> (7 - bit % 8)) & 1;
            acc = (acc << 1) | b;
            k += 1;
            if k == 8 { out.push(acc); acc = 0; k = 0; }
        }
        if k > 0 { out.push(acc << (8 - k)); }
        out.extend_from_slice(&[0; 16]);
        std::fs::write(format!("{}/block{n}.bz2", a[2]), out).unwrap();
    }
}
