//! consume-in-worker-cache harness (research only; see ../README.md).
//!
//! ciwc check FILE.bz2 REF.out          exactness of every arm against libbzip2's output REF.out
//! ciwc time FILE.bz2 W ROUNDS CONSUMER  timed rounds of every arm, rotating order, one TSV row each
//! ciwc one FILE.bz2 W ARM CONSUMER      one run of one arm (for Cachegrind)
//! ciwc err FILE.bz2 W                   the error class each arm gives (malformed-input suite)
//!
//! Arms (all with W decoding threads, the shipped plan for W):
//!   dp       mibz2::decode_parallel only (no consumer): reference
//!   dp+seq   decode_parallel, then the consumer on the calling thread over 1 MiB pieces
//!   dp+par   decode_parallel, then the consumer on W threads over 1 MiB pieces
//!   lent     StreamDecoder blocks consumed on the calling thread as read (no destination)
//!   cb0      the hook installed with no consumer: blocks drained, no destination
//!   cb       the consumer on the worker that decoded the block, in its cache (no destination)
//! CONSUMER: hash | nl | tok

mod consumers;

use consumers::*;
use mibz2::parallel::{block_hook, SLOTS_PER_THREAD};
use mibz2::{Kernels, StreamDecoder};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const PIECE: usize = 1 << 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Consumer {
    None,
    Hash,
    Nl,
    Tok,
}

impl Consumer {
    fn parse(s: &str) -> Consumer {
        match s {
            "none" => Consumer::None,
            "hash" => Consumer::Hash,
            "nl" => Consumer::Nl,
            "tok" => Consumer::Tok,
            _ => panic!("consumer: none|hash|nl|tok"),
        }
    }
}

/// One piece's consumer result, computed wherever the piece is
enum Part {
    None(u64),
    Hash(u64, u32),
    Nl(u64, Vec<u32>),
    Tok(TokPiece),
}

fn consume(c: Consumer, buf: &[u8]) -> Part {
    match c {
        Consumer::None => Part::None(buf.len() as u64),
        Consumer::Hash => Part::Hash(buf.len() as u64, crc32c_update(0, buf)),
        Consumer::Nl => {
            let mut v = Vec::new();
            newlines(buf, &mut v);
            Part::Nl(buf.len() as u64, v)
        }
        Consumer::Tok => Part::Tok(tokenise(buf)),
    }
}

/// The in-order fold of parts: what every arm delivers
#[derive(Default, Debug, Clone, PartialEq, Eq)]
struct Result_ {
    len: u64,
    crc32c: u32,
    newlines: Vec<u64>,
    tok: Acc,
}

struct Fold {
    len: u64,
    crc: u32,
    nl: Vec<u64>,
    tok: TokState,
}

impl Fold {
    fn new() -> Fold {
        Fold {
            len: 0,
            crc: !0,
            nl: Vec::new(),
            tok: TokState::default(),
        }
    }
    fn push(&mut self, p: &Part) {
        match p {
            Part::None(n) => self.len += n,
            Part::Hash(n, c) => {
                self.crc = crc_append(self.crc, *c, *n);
                self.len += n;
            }
            Part::Nl(n, v) => {
                resolve_newlines(v, self.len, &mut self.nl);
                self.len += n;
            }
            Part::Tok(t) => {
                resolve_tok(&mut self.tok, t);
                self.len += t.len;
            }
        }
    }
    fn finish(self) -> Result_ {
        Result_ {
            len: self.len,
            crc32c: !self.crc,
            newlines: self.nl,
            tok: self.tok.acc,
        }
    }
}

fn reference(c: Consumer, data: &[u8]) -> Result_ {
    let mut r = Result_ {
        len: data.len() as u64,
        crc32c: !(!0u32),
        ..Result_::default()
    };
    match c {
        Consumer::None => {}
        Consumer::Hash => r.crc32c = reference_crc32c(data),
        Consumer::Nl => r.newlines = reference_newlines(data),
        Consumer::Tok => r.tok = reference_tok(data),
    }
    r
}

// ---------------------------------------------------------------- arms

fn consume_whole_seq(c: Consumer, out: &[u8]) -> Result_ {
    let mut f = Fold::new();
    for piece in out.chunks(PIECE) {
        f.push(&consume(c, piece));
    }
    f.finish()
}

fn consume_whole_par(c: Consumer, out: &[u8], w: usize) -> Result_ {
    let pieces: Vec<&[u8]> = out.chunks(PIECE).collect();
    let next = AtomicUsize::new(0);
    let slots: Vec<Mutex<Option<Part>>> = (0..pieces.len()).map(|_| Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..w {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= pieces.len() {
                    break;
                }
                *slots[i].lock().unwrap() = Some(consume(c, pieces[i]));
            });
        }
    });
    let mut f = Fold::new();
    for sl in &slots {
        f.push(sl.lock().unwrap().as_ref().unwrap());
    }
    f.finish()
}

/// The production decoder, fed as decode_parallel_shaped feeds it; `each` sees every block
/// in order on the calling thread
fn stream<F: FnMut(&[u8])>(data: &[u8], w: usize, mut each: F) -> Result<u64, mibz2::Error> {
    let mut dec = StreamDecoder::new(w, SLOTS_PER_THREAD * w.max(1), Kernels::detect());
    if dec.is_service() {
        // Only on the i9 at exactly ten threads: the service core's teams finish blocks
        // outside `worker`, where the research hook is. The streaming arms then use the
        // non-service trimmed choice at ten unpinned threads, lazy workers 8/32
        // (`UNPINNED_FROM_TEN`); the dp arms keep production's own route. Logged once.
        static LOGGED: std::sync::Once = std::sync::Once::new();
        LOGGED.call_once(|| eprintln!("stream: service core at {w} threads; using workers(8, 32, lazy)"));
        drop(dec);
        dec = StreamDecoder::workers(8, 32, Kernels::detect(), true);
    }
    std::thread::scope(|s| {
        s.spawn(|| {
            for c in data.chunks(4 << 20) {
                let mut chunk = dec.spare();
                chunk.clear();
                chunk.extend_from_slice(c);
                if dec.write(chunk).is_err() {
                    return;
                }
            }
            dec.close();
        });
        let mut spent = Vec::new();
        let mut blocks = 0u64;
        let r = loop {
            match dec.read_block(std::mem::take(&mut spent)) {
                Ok(Some(b)) => {
                    each(&b);
                    blocks += 1;
                    spent = b;
                }
                Ok(None) => break Ok(blocks),
                Err(e) => break Err(e),
            }
        };
        dec.cancel();
        r
    })
}

fn arm_lent(c: Consumer, data: &[u8], w: usize) -> Result<Result_, mibz2::Error> {
    let mut f = Fold::new();
    stream(data, w, |b| f.push(&consume(c, b)))?;
    Ok(f.finish())
}

/// The consumer on the worker (via the research hook), parts folded in order on the calling
/// thread as their blocks are read; each block's length is checked against its part's
fn arm_cb(c: Consumer, data: &[u8], w: usize) -> Result<Result_, mibz2::Error> {
    let parts: Arc<Mutex<BTreeMap<u64, Part>>> = Arc::new(Mutex::new(BTreeMap::new()));
    let p2 = parts.clone();
    block_hook::set(Some(Arc::new(move |place: u64, bytes: &[u8]| {
        let part = consume(c, bytes);
        p2.lock().unwrap().insert(place, part);
    })));
    let mut f = Fold::new();
    let mut k = 0u64;
    let mut ok = true;
    let r = stream(data, w, |b| {
        let part = parts.lock().unwrap().remove(&k);
        match part {
            Some(p) => {
                let n = match &p {
                    Part::None(n) | Part::Hash(n, _) | Part::Nl(n, _) => *n,
                    Part::Tok(t) => t.len,
                };
                ok &= n == b.len() as u64;
                f.push(&p);
            }
            None => ok = false,
        }
        k += 1;
    });
    block_hook::set(None);
    r?;
    assert!(ok, "cb: a block's part was missing or its length differed");
    Ok(f.finish())
}

fn run_arm(arm: &str, c: Consumer, data: &[u8], w: usize) -> Result<Result_, mibz2::Error> {
    Ok(match arm {
        "dp" => {
            let out = mibz2::decode_parallel(data, w)?;
            let n = out.len() as u64;
            drop(out);
            Result_ {
                len: n,
                crc32c: 0,
                ..Result_::default()
            }
        }
        "dp+seq" => {
            let out = mibz2::decode_parallel(data, w)?;
            consume_whole_seq(c, &out)
        }
        "dp+par" => {
            let out = mibz2::decode_parallel(data, w)?;
            consume_whole_par(c, &out, w)
        }
        "lent" => arm_lent(c, data, w)?,
        "cb0" => arm_cb(Consumer::None, data, w)?,
        "cb" => arm_cb(c, data, w)?,
        _ => panic!("arm"),
    })
}

const ARMS: [&str; 6] = ["dp", "dp+seq", "dp+par", "lent", "cb0", "cb"];

fn minflt() -> i64 {
    unsafe {
        let mut u: libc_rusage = std::mem::zeroed();
        getrusage(0, &mut u);
        u.ru_minflt
    }
}

/// `struct rusage` as Linux x86_64 lays it out (two `timeval`s of two i64, then fourteen
/// longs). SAFETY of the two `getrusage(RUSAGE_SELF = 0, &mut u)` calls: `u` is a zeroed,
/// correctly sized and aligned value the kernel only writes; the return code is not needed
/// (on failure `u` stays zero and the row shows zeros). Measurement fields only.
#[repr(C)]
struct libc_rusage {
    ru_utime: [i64; 2],
    ru_stime: [i64; 2],
    ru_maxrss: i64,
    ru_ixrss: i64,
    ru_idrss: i64,
    ru_isrss: i64,
    ru_minflt: i64,
    ru_majflt: i64,
    ru_nswap: i64,
    ru_inblock: i64,
    ru_oublock: i64,
    ru_msgsnd: i64,
    ru_msgrcv: i64,
    ru_nsignals: i64,
    ru_nvcsw: i64,
    ru_nivcsw: i64,
}

extern "C" {
    fn getrusage(who: i32, usage: *mut libc_rusage) -> i32;
}

fn cpu_us() -> (i64, i64) {
    unsafe {
        let mut u: libc_rusage = std::mem::zeroed();
        getrusage(0, &mut u);
        (
            u.ru_utime[0] * 1_000_000 + u.ru_utime[1],
            u.ru_stime[0] * 1_000_000 + u.ru_stime[1],
        )
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("check") => {
            let data = std::fs::read(&a[2]).unwrap();
            let refo = std::fs::read(&a[3]).unwrap();
            let ws: Vec<usize> = a
                .get(4)
                .map(|s| s.split(',').map(|x| x.parse().unwrap()).collect())
                .unwrap_or(vec![1, 2, 4]);
            for c in [Consumer::Hash, Consumer::Nl, Consumer::Tok] {
                let want = reference(c, &refo);
                let summary = match c {
                    Consumer::Hash => format!("crc32c {:08x}", want.crc32c),
                    Consumer::Nl => format!(
                        "newlines {} sum {}",
                        want.newlines.len(),
                        want.newlines.iter().fold(0u64, |s, &x| s.wrapping_add(x))
                    ),
                    Consumer::Tok => format!("tok {:?}", want.tok),
                    Consumer::None => String::new(),
                };
                for &w in &ws {
                    for arm in ARMS {
                        if arm == "dp" || arm == "cb0" {
                            continue;
                        }
                        let got = run_arm(arm, c, &data, w).expect("decode");
                        let ok = got == want;
                        println!(
                            "check\t{c:?}\tw={w}\t{arm}\t{}\tlen {}\t{summary}",
                            if ok { "EXACT" } else { "MISMATCH" },
                            got.len
                        );
                        assert!(ok, "{arm} {c:?} w={w} differs from the reference");
                    }
                }
            }
            // the decoded bytes themselves, every arm's route: production decode_parallel
            // (dp arms) and the StreamDecoder blocks (lent/cb), against libbzip2
            for &w in &ws {
                let out = mibz2::decode_parallel(&data, w).unwrap();
                assert!(out == refo, "decode_parallel bytes differ");
                let mut cat = Vec::with_capacity(refo.len());
                stream(&data, w, |b| cat.extend_from_slice(b)).unwrap();
                assert!(cat == refo, "stream bytes differ");
                println!("bytes\tw={w}\tdecode_parallel and stream blocks EXACT vs libbzip2 ({} B)", refo.len());
            }
        }
        Some("time") => {
            let data = std::fs::read(&a[2]).unwrap();
            let w: usize = a[3].parse().unwrap();
            let rounds: usize = a[4].parse().unwrap();
            let c = Consumer::parse(&a[5]);
            let arms: Vec<&str> = match a.get(6) {
                Some(s) => s.split(',').map(|x| ARMS.iter().find(|y| **y == x).copied().unwrap()).collect(),
                None => ARMS.to_vec(),
            };
            // warm-up, unrecorded
            for arm in &arms {
                run_arm(arm, c, &data, w).unwrap();
            }
            println!("round\tw\tconsumer\tarm\twall_ms\tuser_ms\tsys_ms\tminflt\tout_bytes");
            for r in 0..rounds {
                for j in 0..arms.len() {
                    let arm = arms[(j + r) % arms.len()];
                    let (u0, s0) = cpu_us();
                    let f0 = minflt();
                    let t = Instant::now();
                    let res = run_arm(arm, c, &data, w).unwrap();
                    let wall = t.elapsed().as_secs_f64() * 1e3;
                    let (u1, s1) = cpu_us();
                    let f1 = minflt();
                    println!(
                        "{r}\t{w}\t{}\t{arm}\t{wall:.3}\t{:.3}\t{:.3}\t{}\t{}",
                        a[5],
                        (u1 - u0) as f64 / 1e3,
                        (s1 - s0) as f64 / 1e3,
                        f1 - f0,
                        res.len
                    );
                }
            }
        }
        Some("one") => {
            let data = std::fs::read(&a[2]).unwrap();
            let w: usize = a[3].parse().unwrap();
            let r = run_arm(&a[4], Consumer::parse(&a[5]), &data, w).unwrap();
            eprintln!("len {} crc32c {:08x} nl {} tok {:?}", r.len, r.crc32c, r.newlines.len(), r.tok.kinds);
        }
        Some("simsvc") => {
            // The service-core fallback under the i9's simulated machine facts (the decoder
            // reads them through `with_machine` on this thread): at 10 threads the streaming
            // arms must still give every block's part through the hook, exactly.
            let data = std::fs::read(&a[2]).unwrap();
            let refo = std::fs::read(&a[3]).unwrap();
            let m = mibz2::parallel::Machine::service_target();
            let svc = mibz2::parallel::with_machine(m.clone(), || {
                StreamDecoder::new(10, 40, Kernels::detect()).is_service()
            });
            println!("simulated i9: StreamDecoder::new(10, 40) is_service = {svc}");
            for c in [Consumer::Hash, Consumer::Nl, Consumer::Tok] {
                let want = reference(c, &refo);
                for arm in ["lent", "cb"] {
                    let got = mibz2::parallel::with_machine(m.clone(), || run_arm(arm, c, &data, 10))
                        .expect("decode");
                    assert!(got == want, "{arm} {c:?} differs under the simulated i9");
                    println!("simsvc\t{c:?}\tw=10\t{arm}\tEXACT");
                }
            }
        }
        Some("err") => {
            let data = std::fs::read(&a[2]).unwrap();
            let w: usize = a[3].parse().unwrap();
            for arm in ["dp", "lent", "cb"] {
                let e = run_arm(arm, Consumer::Tok, &data, w).err();
                println!("{arm}\t{:?}", e.map(|e| e.kind));
            }
        }
        _ => {
            eprintln!("usage: see src/main.rs");
            std::process::exit(2);
        }
    }
}
