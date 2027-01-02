//! One in-memory decode through the public reader's own pool, with every thread's spans (waits.rs).
//!
//! `waits_driver FILE WORKERS CALLS ends|hash OUT_BYTES`: one untimed call, then CALLS timed ones, a JSON line each.
//! `ends` takes each block and reads nothing. `hash` hashes every byte on the calling thread, with ab's own hash.
//! Time a thread spent in no span is given as `start` (before its first), `end` (after its last) and `between`.
use mibz2::waits::{self, Span};
use std::collections::BTreeMap;
use std::io::BufRead;
use std::sync::Arc;

#[derive(Clone)]
struct Input(Arc<Vec<u8>>);
impl AsRef<[u8]> for Input {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// ab's four-lane hash of the output
struct Hash {
    h: [u64; 4],
    tail: Vec<u8>,
    n: u64,
}

impl Hash {
    fn new() -> Self {
        Hash { h: [1, 2, 3, 4], tail: Vec::new(), n: 0 }
    }
    #[inline]
    fn block(h: &mut [u64; 4], b: &[u8]) {
        for (h, w) in h.iter_mut().zip(b.chunks_exact(8)) {
            *h = (*h ^ u64::from_le_bytes(w.try_into().unwrap())).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(31);
        }
    }
    fn add(&mut self, mut b: &[u8]) {
        self.n += b.len() as u64;
        if !self.tail.is_empty() {
            let k = (32 - self.tail.len()).min(b.len());
            self.tail.extend_from_slice(&b[..k]);
            b = &b[k..];
            if self.tail.len() < 32 {
                return;
            }
            Self::block(&mut self.h, &self.tail);
            self.tail.clear();
        }
        let mut c = b.chunks_exact(32);
        for x in &mut c {
            Self::block(&mut self.h, x);
        }
        self.tail.extend_from_slice(c.remainder());
    }
    fn end(mut self) -> u64 {
        self.tail.resize(32, 0);
        Self::block(&mut self.h, &self.tail);
        self.h.iter().fold(self.n, |a, &x| a.rotate_left(13).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ x)
    }
}

fn decode(data: &Input, workers: usize, hash: bool) -> (u64, u64, u64, Option<u64>) {
    let mut h = Hash::new();
    let mut bytes = 0;
    let t0 = waits::now();
    let mut r = mibz2::BzReader::parallel_in_memory_as(data.clone(), workers + 1, Some(workers));
    loop {
        let b = r.fill_buf().expect("decode");
        let n = b.len();
        if n == 0 {
            break;
        }
        if hash {
            let _span = waits::open("hash");
            h.add(b);
        }
        bytes += n as u64;
        r.consume(n);
    }
    // (dropping the reader joins its workers, so every span is in and ends inside the timed call)
    drop(r);
    (t0, waits::now(), bytes, hash.then(|| h.end()))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let usage = "waits_driver FILE WORKERS CALLS ends|hash OUT_BYTES";
    let data = Input(Arc::new(std::fs::read(a.get(1).expect(usage)).expect("the file")));
    let (workers, calls): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let hash = match a[4].as_str() {
        "hash" => true,
        "ends" => false,
        _ => panic!("{usage}"),
    };
    let want: u64 = a[5].parse().unwrap();
    let check = decode(&data, workers, true).3.unwrap();
    // (with `WAITS_RECORD=0` there are no spans, and so no threads in the lines)
    let caller = waits::take().iter().find(|s| s.kind == "hash").map(|s| s.thread);
    for call in 0..calls {
        let (t0, t1, bytes, got) = decode(&data, workers, hash);
        assert_eq!(bytes, want, "output length");
        assert!(got.is_none_or(|g| g == check), "the output changed");
        let mut by: BTreeMap<u32, Vec<Span>> = BTreeMap::new();
        for s in waits::take() {
            by.entry(s.thread).or_default().push(s);
        }
        let mut threads = Vec::new();
        for (id, mut spans) in by {
            // (a worker that did nothing at all still has the instant it began)
            if spans.len() > 1 {
                spans.retain(|s| s.kind != "here");
            }
            spans.sort_by_key(|s| (s.from_ns, std::cmp::Reverse(s.to_ns)));
            let mut kinds: BTreeMap<&str, (u32, i64, i64)> = BTreeMap::new();
            let mut open: Vec<Span> = Vec::new();
            for s in &spans {
                let (wall, cpu) = ((s.to_ns - s.from_ns) as i64, s.cpu_ns as i64);
                while open.last().is_some_and(|o| o.to_ns <= s.from_ns) {
                    open.pop();
                }
                // (a wait inside a decode, such as for the lock, is the wait's and not the decode's)
                if let Some(o) = open.last() {
                    let k = kinds.get_mut(o.kind).unwrap();
                    k.1 -= wall;
                    k.2 -= cpu;
                }
                let k = kinds.entry(s.kind).or_default();
                k.0 += 1;
                k.1 += wall;
                k.2 += cpu;
                open.push(*s);
            }
            kinds.remove("here"); // (it has no length)
            let first = spans[0].from_ns;
            let last = spans.iter().map(|s| s.to_ns).max().unwrap();
            assert!(t0 <= first && last <= t1, "a span outside its call");
            let inside: i64 = kinds.values().map(|k| k.1).sum();
            let ms = |x: i64| x as f64 / 1e6;
            let list: Vec<String> = kinds.iter().map(|(k, v)| format!("\"{k}\":[{},{:.4},{:.4}]", v.0, ms(v.1), ms(v.2))).collect();
            threads.push(format!(
                "{{\"caller\":{},\"start\":{:.4},\"end\":{:.4},\"between\":{:.4},\"spans\":{{{}}}}}",
                Some(id) == caller, ms((first - t0) as i64), ms((t1 - last) as i64), ms((last - first) as i64 - inside), list.join(",")
            ));
        }
        println!("{{\"call\":{call},\"ms\":{:.4},\"hash\":\"{check:016x}\",\"threads\":[{}]}}", (t1 - t0) as f64 / 1e6, threads.join(","));
    }
}
