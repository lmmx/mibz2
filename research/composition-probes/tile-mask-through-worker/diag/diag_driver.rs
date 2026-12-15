// Lab driver for the checked full pin only. `clean` is the reference package, `masks` the
// same package with the Huffman stage replaced by scanner M plus the independent receiver.
extern crate clean;
extern crate masks;
use std::{env, fs, hint::black_box, io::Write, time::Instant};
unsafe extern "C" {
    fn through_timing(reset: i32, res: *mut u64);
    fn through_mode(m: i32);
}
macro_rules! make_scan {
    ($name:ident, $lib:ident) => {
        // Every block's symbols; `full` also folds their content.
        #[inline(never)]
        fn $name(input: &[u8], full: bool) -> (usize, usize, u64) {
            use $lib::stream::{Event, Scanner, SliceSource};
            let mut sc = Scanner::new(SliceSource(input));
            let mut tmp = Vec::new();
            let (mut n, mut b, mut h) = (0, 0, 0_u64);
            while let Event::Block { symbols, end, .. } = sc.next(tmp).unwrap() {
                tmp = symbols.syms;
                let k = black_box(&tmp).len();
                if full {
                    for &s in &tmp {
                        h = h.wrapping_mul(0x100000001b3) ^ s as u64;
                    }
                }
                n += k;
                b += 1;
                h = h.wrapping_mul(1000003) ^ end ^ (k as u64).rotate_left(42);
            }
            (n, b, h)
        }
    };
}
make_scan!(scan_n, clean);
make_scan!(scan_r, masks);
fn main() {
    let args: Vec<_> = env::args().collect();
    let one = fs::read(&args[2]).unwrap();
    assert_eq!(one.len(), 11854933);
    let input = one.repeat(4);
    match args[1].as_str() {
        "verify" => {
            let a = scan_n(&input, true);
            println!("scan N {} {} {:x}", a.0, a.1, a.2);
            for mode in [2, 1] {
                unsafe { through_mode(mode) };
                let b = scan_r(&input, true);
                println!("scan receiver {} {} {} {:x}", mode, b.0, b.1, b.2);
                assert_eq!(a, b);
            }
            unsafe { through_mode(2) };
            let x = clean::decode(&one).unwrap();
            let y = masks::decode(&one).unwrap();
            assert_eq!(x.len(), 209700196);
            assert!(x == y);
            fs::File::create(&args[3]).unwrap().write_all(&y).unwrap();
            let y4 = masks::decode(&input).unwrap();
            assert!(y4.len() == 4 * x.len() && y4.chunks(x.len()).all(|c| c == &x[..]));
            unsafe { through_mode(1) };
            assert!(masks::decode(&one).unwrap() == x);
            println!("decode S (receiver 2) single and x4, R (receiver 1) single, byte-identical to N, {} bytes per copy", x.len());
        }
        "time" => {
            let target = scan_n(&input, false);
            assert_eq!((target.0, target.1), (99917196, 1724));
            println!("i arm wall_ns build_ns scan_ns recover_ns words receipts runs longs out_bytes");
            for (j, key) in args[3].bytes().enumerate() {
                let mut m = [0_u64; 8];
                unsafe { through_mode(if key == b'S' || key == b's' { 2 } else { 1 }) };
                unsafe { through_timing(1, m.as_mut_ptr()) };
                let t = Instant::now();
                let size = match key {
                    b'N' => clean::decode(black_box(&input)).unwrap().len(),
                    b'R' | b'S' => masks::decode(black_box(&input)).unwrap().len(),
                    b'n' => { assert_eq!(scan_n(black_box(&input), false), target); 0 }
                    b'r' | b's' => { assert_eq!(scan_r(black_box(&input), false), target); 0 }
                    _ => panic!("arm"),
                };
                let ns = t.elapsed().as_nanos();
                unsafe { through_timing(0, m.as_mut_ptr()) };
                if key == b'N' || key == b'R' || key == b'S' {
                    assert_eq!(size, 4 * 209700196);
                }
                println!("{} {} {} {} {} {} {} {} {} {} {}", j, key as char, ns, m[0], m[1], m[2],
                         m[3], m[4], m[5], m[6], size); eprintln!("{} second_recover_ns {}", key as char, m[7]);
            }
        }
        _ => panic!("mode"),
    }
}
