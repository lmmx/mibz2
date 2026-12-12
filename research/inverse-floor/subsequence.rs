#![forbid(unsafe_code)]
mod erase;
mod lap;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = std::fs::read(&args[1]).unwrap();
    let raw = std::fs::read(&args[2]).unwrap();
    let mut at = 0;
    println!("id\tn\tmaster\tcommands\tindex\tuses\tbytes\tmaster_counts\tcounts\tdecoded\theader");
    let mut id = 0;
    let k = mibz2::Kernels::detect();
    lap::scan(
        &data,
        |b| {
            let l = lap::Lap::new(b);
            let (x, c, d) = erase::check(&l, 8, 8);
            let mut out = vec![];
            mibz2::rle::unrle(&x.spell(), &mut out, k).unwrap();
            assert_eq!(mibz2::crc::crc32(&out, k), b.crc);
            assert!(out == raw[at..at + out.len()]);
            at += out.len();
            println!(
                "{id}\t{}\t{}\t{}\t{}\t{}\t{}\t{c}\t{d}\t{}\t{}",
                x.n,
                x.master().len(),
                x.commands.len(),
                x.index.len(),
                x.uses.len(),
                x.payload(),
                out.len(),
                std::mem::size_of::<erase::Book>()
            );
            id += 1;
        },
        |_| {},
    );
    assert_eq!(at, raw.len());
}
