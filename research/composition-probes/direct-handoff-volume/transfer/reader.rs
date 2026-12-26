// Extra checks only in the private reader test binary, run single-file.
use std::sync::atomic::{AtomicUsize, Ordering};

static READER_FRONT: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];

#[test]
fn actual_readers_visit_the_front() {
    use std::io::Read;
    let input = std::env::var_os("HANDOFF_BZ").unwrap();
    for n in [1, 4] {
        let mut truth = std::fs::File::open(std::env::var_os("HANDOFF_RAW").unwrap()).unwrap();
        for c in &READER_FRONT {
            c.store(0, Ordering::SeqCst);
        }
        let mut source = if n == 1 {
            crate::BzReader::new(std::fs::File::open(&input).unwrap())
        } else {
            crate::BzReader::parallel(std::fs::File::open(&input).unwrap(), n)
        };
        let mut a = vec![0_u8; 65_536];
        let mut b = vec![0_u8; 65_536];
        let mut total = 0;
        loop {
            let n = source.read(&mut a).unwrap();
            if n == 0 {
                break;
            }
            truth.read_exact(&mut b[..n]).unwrap();
            assert!(a[..n] == b[..n], "reader mismatch after {total}");
            total += n;
        }
        drop(source);
        assert_eq!(truth.read(&mut b).unwrap(), 0);
        let [first, retry] = READER_FRONT.each_ref().map(|c| c.load(Ordering::SeqCst));
        println!("reader {n} built={first} retry={retry} bytes={total}");
        assert!(ready() && first > 0 && retry <= first);
    }
}
