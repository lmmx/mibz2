#![forbid(unsafe_code)]
mod fringebuild;
use fringebuild::{playback::Playback, Book};
include!("input.rs");
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let mut b = Book::<16>::default();
    let mut reader = Playback::default();
    let mut open = OpenCells::default();
    let (mut out, mut buf, mut test) = (Vec::new(), Vec::new(), Vec::new());
    let mut counts =
        String::from("id,n,m,steps,bytes,reader,output,batches,seed,over,positive,long,deep\n");
    for z in &blocks {
        let r = z.r.records();
        let n = z.n as u32;
        let p = z.p;
        assert!(b.starts(r, n, p));
        let old = b.program().to_vec();
        assert!(reader.spell(&mut b, &mut test));
        assert_eq!(old, b.program());
        buf.clear();
        assert!(open.invert_runs(&z.r, z.n, p, &mut buf, k));
        assert!(test == buf);
        out.clear();
        rle::unrle(&test, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), z.crc);
        let [seed, over, positive, long, deep] = b.playback_counts();
        counts += &format!(
            "{},{},{},{},{},{},{},{},{seed},{over},{positive},{long},{deep}\n",
            z.id,
            z.n,
            b.counts()[0],
            b.counts()[3],
            b.space()[1],
            reader.space(),
            test.capacity(),
            reader.batches()
        );
    }
    fs::write(&args[3], counts).unwrap();
    eprintln!("{} all {} Open, one cycle, slot restoration, all bytes and CRC, book/total {:?} reader {} output {}",args[2],blocks.len(),b.space(),reader.space(),test.capacity());
    let mut times = Vec::new();
    for rep in 0..5 {
        for i in 0..4 {
            let arm = if rep % 2 == 0 { i } else { 3 - i };
            for z in &blocks {
                let r = z.r.records();
                let n = z.n as u32;
                let p = z.p;
                let now = Instant::now();
                let name = match arm {
                    0 => {
                        buf.clear();
                        assert!(open.invert_runs(&z.r, z.n, p, &mut buf, k));
                        black_box(&buf);
                        "open"
                    }
                    1 => {
                        assert!(b.starts(r, n, p));
                        black_box(&b);
                        "starts"
                    }
                    2 => {
                        assert!(b.starts(r, n, p));
                        assert!(reader.walk::<32>(&mut b));
                        black_box((&reader, &b));
                        "walk"
                    }
                    _ => {
                        test.clear();
                        assert!(b.starts(r, n, p));
                        assert!(reader.spell(&mut b, &mut test));
                        black_box(&test);
                        "complete"
                    }
                };
                times.push((rep, z.id, name, now.elapsed().as_nanos()))
            }
        }
    }
    println!("group,rep,id,arm,ns");
    for (rep, id, name, ns) in times {
        println!("{},{rep},{id},{name},{ns}", args[2])
    }
}
