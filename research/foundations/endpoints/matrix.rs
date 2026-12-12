//! Matched serial study on the pinned single input. All timed routes decode from
//! bzip2 and verify both kinds of CRC. Only the explicit oracle cells substitute
//! a result in the inverse. The C++ research code trusts its run records.
use mibz2::{
    bits::Bits,
    block::{read_item_with_scratch, Item, ScanScratch},
    bwt::{InverseBwt, OpenCells},
    crc::crc32,
    decode_block,
    rle::unrle,
    runs::{front, takes_runs, Runs},
    Kernels, Scratch,
};
use std::{env, fs, hint::black_box, os::raw::c_void, time::Instant};
#[repr(C)]
#[derive(Default)]
struct Meter {
    construction: u64,
    setup: u64,
    emit: u64,
    description: u64,
    delivery: u64,
}
#[repr(C)]
struct Raw {
    count: usize,
    mark: usize,
    n: usize,
    a: *const u16,
}
#[link(name = "span", kind = "static")]
#[link(name = "stdc++")]
extern "C" {
    fn oracle_store(a: *const Raw) -> *mut c_void;
    fn oracle_release(f: *mut c_void);
    fn trial_block(mode: i32, f: *const c_void, a: *const Raw, out: *mut u8, m: *mut Meter);
}
struct Frame(*mut c_void);
impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            oracle_release(self.0);
        }
    }
}
fn cpu_ns() -> u64 {
    fs::read_to_string("/proc/thread-self/schedstat")
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

fn main() {
    let mut args = env::args().skip(1);
    let data = fs::read(args.next().unwrap()).unwrap();
    let ref_out = fs::read(args.next().unwrap()).unwrap();
    let passes: usize = args.next().unwrap().parse().unwrap();
    let cells = args.next().unwrap_or_else(|| "OABCDE".to_string());
    let methods = b"OABCDEFGHIJKLMNPQR";
    let mut store: Vec<Frame> = vec![];
    let mut symbols = vec![];
    let mut scan = ScanScratch::default();
    let mut small = Scratch::<OpenCells>::default();
    let mut records = Runs::default();
    let mut ll: Vec<u8> = Vec::with_capacity(900000);
    let mut output = Vec::with_capacity(ref_out.len());
    let mut open = OpenCells::default();
    let k = Kernels::detect();
    println!("pass,cell,wall_ns,cpu_ns,parse_ns,front_ns,inverse_ns,finish_ns,small_ns,construct_ns,prepare_ns,write_ns,grammar_bytes,span_bytes,delivered");
    for h in 0..=passes * cells.len() {
        let (pass, cell) = if h == 0 {
            (0, b'O')
        } else {
            let u = (h - 1) / cells.len();
            (u + 1, cells.as_bytes()[(h - 1 + u) % cells.len()])
        };
        let mode = methods.iter().position(|&s| s == cell).unwrap();
        let mut meter = Meter::default();
        let (mut parse, mut make, mut inv, mut finish, mut tiny) = (0u64, 0u64, 0u64, 0u64, 0u64);
        let mut pos = 0;
        let mut big = 0;
        let mut blocks = 0;
        let mut rows = 0;
        output.clear();
        let t = cpu_ns();
        let begin = Instant::now();
        while pos < data.len() {
            assert_eq!(&data[pos..pos + 4], b"BZh9");
            let mut br = Bits::at(&data, 8 * (pos as u64 + 4));
            let mut combined = 0u32;
            loop {
                let q = Instant::now();
                let item = read_item_with_scratch(&mut br, 9, symbols, &mut scan).unwrap();
                parse += q.elapsed().as_nanos() as u64;
                let b = match item {
                    Item::End(crc) => {
                        assert_eq!(combined, crc);
                        symbols = Vec::new();
                        break;
                    }
                    Item::Block(b) => b,
                };
                let q = Instant::now();
                if b.syms.len() > 2000 {
                    assert!(takes_runs(&b));
                    let n = front(&b, &mut records, k).unwrap();
                    assert!(n > 500000 && n <= 900000);
                    rows += n;
                    let raw = Raw {
                        count: records.records().len(),
                        mark: b.orig_ptr as usize,
                        n,
                        a: records.records().as_ptr(),
                    };
                    make += q.elapsed().as_nanos() as u64;
                    let q = Instant::now();
                    if h == 0 {
                        store.push(Frame(unsafe { oracle_store(&raw) }));
                    }
                    if mode == 0 {
                        assert!(open.invert_runs(&records, n, b.orig_ptr, &mut ll, k));
                        assert_eq!(ll.len(), n);
                    } else {
                        ll.resize(n, 0);
                        let mut r = Meter::default();
                        unsafe {
                            trial_block(mode as i32, store[big].0, &raw, ll.as_mut_ptr(), &mut r);
                        }
                        meter.construction += r.construction;
                        meter.setup += r.setup;
                        meter.emit += r.emit;
                        meter.description += r.description;
                        meter.delivery += r.delivery;
                    }
                    inv += q.elapsed().as_nanos() as u64;
                    big += 1;
                    let q = Instant::now();
                    let off = output.len();
                    unrle(&ll, &mut output, k).unwrap();
                    assert_eq!(crc32(&output[off..], k), b.crc);
                    finish += q.elapsed().as_nanos() as u64;
                } else {
                    assert_eq!(decode_block(&b, k, &mut small, &mut output).unwrap(), b.crc);
                    tiny += q.elapsed().as_nanos() as u64;
                }
                combined = combined.rotate_left(1) ^ b.crc;
                blocks += 1;
                symbols = b.syms;
            }
            assert!(!br.overran());
            pos = br.bit_pos().div_ceil(8) as usize;
        }
        black_box(&output);
        let elapsed = begin.elapsed().as_nanos();
        let cpu = cpu_ns() - t;
        assert_eq!((rows, big, blocks), (209697662, 233, 431));
        assert!(output == ref_out);
        if h != 0 {
            println!(
                "{pass},{},{elapsed},{cpu},{parse},{make},{inv},{finish},{tiny},{},{},{},{},{},{}",
                cell as char,
                meter.construction,
                meter.setup,
                meter.emit,
                meter.description,
                meter.delivery,
                output.len()
            );
        }
    }
}
