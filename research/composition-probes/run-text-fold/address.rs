#![forbid(unsafe_code)]
mod window;
include!("input.rs");
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let mut w = window::Product::<32>::default();
    let mut o = OpenCells::default();
    let (mut buf, mut out) = (Vec::new(), Vec::new());
    let f = fs::read_to_string(format!("overlap-{}.csv", args[2])).unwrap();
    let mut expected = f
        .lines()
        .skip(1)
        .map(|r| {
            r.split(',')
                .map(|v| v.parse::<usize>().unwrap())
                .collect::<Vec<_>>()
        })
        .filter(|x| x[2] == 32);
    println!("id,n,writes,patch,extra,words,v,pos,seed,natural,best,warm,belady,warmbelady");
    for b in blocks {
        let a = expected.next().unwrap();
        assert_eq!(a[0], b.id);
        assert!(w.build::<false>(b.r.records(), b.n as u32, b.p));
        let (actual, c) = w.address(b.r.records());
        assert_eq!([c[0], c[4], c[5]], [a[12], a[29], a[33]]);
        buf.clear();
        assert!(o.invert_runs(&b.r, b.n, b.p, &mut buf, k));
        if buf != actual {
            panic!("block {}", b.id)
        }
        out.clear();
        rle::unrle(&actual, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), b.crc);
        println!(
            "{},{},{}",
            b.id,
            b.n,
            c.iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(",")
        );
    }
    assert!(expected.next().is_none());
}
