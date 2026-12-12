extern crate clean;
extern crate masks;
use std::{env, fs, hint::black_box, time::Instant};
unsafe extern "C" {
    fn request(m: i32, res: *mut u64);
}
#[derive(Default, PartialEq, Debug)]
struct Value {
    symbols: usize,
    blocks: usize,
    rows: usize,
    runs: usize,
    key: u64,
}
macro_rules! scan {
    ($name:ident,$lib:ident) => {
        #[inline(never)]
        fn $name(input: &[u8], verify: bool, mode: u8) -> (Value, u64, Vec<u16>) {
            use $lib::{
                runs::{front, Runs},
                stream::{Event, Scanner, SliceSource},
                Kernels,
            };
            let mut scan = Scanner::new(SliceSource(input));
            let mut buf = Vec::new();
            let mut runs = Runs::default();
            let k = Kernels::detect();
            let mut spent = 0;
            let mut v = Value::default();
            let mut check = Vec::new();
            while let Event::Block { symbols, end, .. } = scan.next(buf).unwrap() {
                let now = Instant::now();
                let (n, num, counted) = if mode != b'D' {
                    let n = front(&symbols, &mut runs, k).unwrap();
                    (n, symbols.syms.len(), black_box(runs.records()))
                } else {
                    let a = black_box(symbols.syms.as_slice());
                    (
                        a[0] as usize | (a[1] as usize) << 16,
                        a[2] as usize | (a[3] as usize) << 16,
                        &a[4..],
                    )
                };
                spent += now.elapsed().as_nanos() as u64;
                v.rows += n;
                v.runs += counted.len();
                v.symbols += num;
                v.blocks += 1;
                v.key = v.key.wrapping_mul(1000003)
                    ^ end
                    ^ (n as u64).rotate_left(42)
                    ^ (counted.len() as u64).rotate_left(27);
                if verify {
                    check.extend_from_slice(counted);
                }
                buf = symbols.syms;
            }
            (v, spent, check)
        }
    };
}
scan!(reference, clean);
scan!(fresh, masks);
fn main() {
    let args: Vec<_> = env::args().collect();
    let one = fs::read(&args[1]).unwrap();
    assert_eq!(one.len(), 11854933);
    let mut m = [0_u64; 7];
    let (v, _, checks) = reference(&one, true, b'N');
    assert_eq!((v.symbols, v.rows, v.blocks), (24979299, 209706557, 431));
    for key in args[2]
        .bytes()
        .filter(|x| *x != b'N')
        .collect::<std::collections::BTreeSet<u8>>()
    {
        unsafe { request(key as i32, m.as_mut_ptr()) };
        let (w, _, controlled) = fresh(&one, true, key);
        assert_eq!(w, v);
        assert!(controlled == checks);
    }
    drop(checks);
    let input = one.repeat(4);
    let target = reference(&input, false, b'N').0;
    println!("i arm wall_ns build_ns walk_ns table_ns spell_ns front_ns words receipts runs n records hash");
    for (i, key) in args[2].bytes().enumerate() {
        unsafe { request(key as i32, m.as_mut_ptr()) };
        let t = Instant::now();
        let (v, f, _) = if key == b'N' {
            reference(&input, false, b'N')
        } else {
            fresh(&input, false, key)
        };
        let ns = t.elapsed().as_nanos();
        unsafe { request(0, m.as_mut_ptr()) };
        assert_eq!(v, target);
        println!(
            "{} {} {} {} {} {} {} {} {} {} {} {} {} {:x}",
            i,
            key as char,
            ns,
            m[0],
            m[1],
            m[2],
            m[3],
            f,
            v.symbols,
            m[5],
            m[6],
            v.rows,
            v.runs,
            v.key
        );
    }
}
