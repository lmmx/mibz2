// Private experimental scanner. Filtered to exactly the pin by its driver.
extern crate clean;
extern crate masks;
use std::{env, fs, hint::black_box, time::Instant};
unsafe extern "C" {
    fn request(m: i32, res: *mut u64);
}
macro_rules! make_scan {
    ($name:ident,$lib:ident,$sum:expr) => {
        #[inline(never)]
        fn $name(input: &[u8]) -> (usize, usize, u64) {
            use $lib::stream::{Event, Scanner, SliceSource};
            let mut sc = Scanner::new(SliceSource(input));
            let mut tmp = Vec::new();
            let mut n = 0;
            let mut b = 0;
            let mut h = 0_u64;
            while let Event::Block { symbols, end, .. } = sc.next(tmp).unwrap() {
                tmp = symbols.syms;
                let k: usize = $sum(black_box(&tmp));
                n += k;
                b += 1;
                h = h.wrapping_mul(1000003) ^ end ^ (k as u64).rotate_left(42);
            }
            (n, b, h)
        }
    };
}
make_scan!(reference, clean, |a: &Vec<u16>| a.len());
make_scan!(fresh, masks, |a: &Vec<u16>| a[0] as usize
    | (a[1] as usize) << 16);
fn main() {
    let args: Vec<_> = env::args().collect();
    let input = fs::read(&args[1]).unwrap().repeat(4);
    assert_eq!(input.len(), 4 * 11854933);
    let target = reference(&input);
    assert_eq!((target.0, target.1), (99917196, 1724));
    println!("i arm wall_ns build_ns walk_ns words receipts bits runs hash");
    for (j, key) in args[2].bytes().enumerate() {
        let mut m = [0_u64; 6];
        unsafe { request(key as i32, m.as_mut_ptr()) };
        let t = Instant::now();
        let z = if key == b'N' {
            reference(&input)
        } else {
            fresh(&input)
        };
        let ns = t.elapsed().as_nanos();
        unsafe { request(0, m.as_mut_ptr()) };
        assert_eq!(z, target);
        println!(
            "{} {} {} {} {} {} {} {} {} {:x}",
            j, key as char, ns, m[0], m[1], m[2], m[3], m[4], m[5], z.2
        );
    }
}
