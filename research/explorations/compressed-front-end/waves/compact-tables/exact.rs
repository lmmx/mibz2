//! exact FILE BITSFILE : every pair of neighbouring blocks through two lanes against the shipped stage
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::fs::read(&a[0]).unwrap();
    let bits: Vec<u64> = std::fs::read_to_string(&a[1]).unwrap().lines().map(|l| l.split(' ').nth(2).unwrap().parse().unwrap()).collect();
    let mut s = cfe_lanes::Decoder::<cfe_lanes::tree::Plain>::default();
    let mut o = [cfe_lanes::Block::default(), cfe_lanes::Block::default()];
    let mut st = mibz2::cfe::Stage::default();
    let (mut n, mut asked) = (0, 0);
    for p in bits.windows(2) {
        s.two([&d, &d], [p[0], p[1]], 9, &mut o);
        for k in 0..2 {
            let (r, end) = st.read(&d, p[k], 9);
            let r = r.unwrap().ok().unwrap();
            if o[k].shipped.is_some() { asked += 1; continue; }
            assert!(o[k].bytes[..] == *r.bytes(), "bytes, block at {}", p[k]);
            assert!(o[k].pos256[..] == *r.pos256(), "256");
            assert_eq!(o[k].end, end);
            n += 1;
        }
    }
    println!("{n} readings equal, shipped asked {asked}");
}
