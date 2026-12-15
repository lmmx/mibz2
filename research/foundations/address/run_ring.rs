//! All modes decode every copy. Measure only after a complete byte comparison.
#![forbid(unsafe_code)]
use mibz2::{advance, placed, pooled};
use std::{
    env, fs,
    hint::black_box,
    io::Write,
    process::{Command, Stdio},
    time::Instant,
};

#[derive(Default, Clone)]
struct Observe {
    sum: u64,
    offset: usize,
    partial: u64,
    calls: usize,
}
impl Observe {
    fn put(&mut self, b: &[u8]) {
        let mut p = b;
        self.calls += 1;
        if self.offset % 8 != 0 {
            let n = p.len().min(8 - self.offset % 8);
            for (i, &v) in p[..n].iter().enumerate() {
                self.partial |= (v as u64) << (8 * (self.offset % 8 + i));
            }
            self.offset += n;
            p = &p[n..];
            if self.offset % 8 == 0 {
                self.sum = self.sum.wrapping_add(self.partial);
                self.partial = 0;
            }
            if p.is_empty() {
                return;
            }
        }
        let mut words = p.chunks_exact(8);
        for x in &mut words {
            self.sum = self
                .sum
                .wrapping_add(u64::from_le_bytes(x.try_into().unwrap()));
        }
        let tail = words.remainder();
        if !tail.is_empty() {
            let mut z = [0; 8];
            z[..tail.len()].copy_from_slice(tail);
            self.partial = u64::from_le_bytes(z);
        }
        self.offset += p.len();
    }
    fn finish(&self) -> (usize, u64) {
        (self.offset, self.sum.wrapping_add(self.partial))
    }
}

fn go(c: u8, inp: &[u8], w: usize, ring: usize, recv: impl FnMut(&[u8])) -> advance::PlacedStats {
    match c {
        b'O' => {
            let q = pooled::decode_pooled_with_reuse(inp, w + 1, w, false, recv).unwrap();
            assert!(!q.fallback);
            advance::PlacedStats::default()
        }
        b'0' | b'4' => {
            let q =
                placed::decode_placed_with(inp, w + 1, w, ring, (c - b'0') as usize, recv).unwrap();
            advance::PlacedStats {
                placed: q.placed,
                offset_wait_ns: q.offset_wait_ns,
                ring_wait_ns: q.ring_wait_ns,
                window_wait_ns: q.window_wait_ns,
                deferred: q.deferred,
                max_unconsumed: q.max_unconsumed,
                fallback: q.fallback,
                ..Default::default()
            }
        }
        b'A' | b'P' => advance::decode_with(inp, w + 1, w, ring, c == b'P', &[], recv).unwrap(),
        _ => panic!(),
    }
}
fn bz(b: &[u8], level: &str) -> Vec<u8> {
    let mut q = Command::new("bzip2")
        .arg("-c")
        .arg(level)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = q.stdin.take().unwrap();
    let data = b.to_vec();
    let run = std::thread::spawn(move || stdin.write_all(&data).unwrap());
    let o = q.wait_with_output().unwrap();
    run.join().unwrap();
    assert!(o.status.success());
    o.stdout
}
fn cases() {
    let mut random = 9u64;
    let mut word = || {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        random
    };
    let mut cases = vec![
        b"".to_vec(),
        b"BZh".to_vec(),
        b"BZh9".to_vec(),
        b"BZh1\x31\x41\x59\x26\x53\x59".to_vec(),
    ];
    for x in [
        b"".to_vec(),
        b"a".to_vec(),
        vec![65; 5000],
        vec![42; 2_650_000],
        (0..284_019).map(|i| ((i % 71) ^ (i % 167)) as u8).collect(),
        (0..252_431).map(|_| word() as u8).collect(),
    ] {
        cases.push(bz(&x, "-1"));
    }
    let mut multi = cases[5].clone();
    multi.extend_from_slice(cases.last().unwrap());
    multi.extend(bz(&vec![66; 550_000], "-9"));
    multi.extend_from_slice(&cases[4]);
    let extras: Vec<_> = (0..multi.len() as u64 * 8).step_by(1501).collect();
    cases.push(multi.clone());
    for _ in 0..25 {
        cases.push(multi[..word() as usize % multi.len()].to_vec());
    }
    for _ in 0..45 {
        let mut flip = multi.clone();
        let j = word() as usize % flip.len();
        flip[j] ^= 1u8 << (word() % 8);
        cases.push(flip);
    }
    let (mut checked, mut ok, mut errors, mut fallback, mut lent) = (0, 0, 0, 0, 0);
    for (t, b) in cases.iter().enumerate() {
        for w in [1, 3] {
            let want = mibz2::decode_parallel(b, w + 1);
            for h in [false, true] {
                for p in [65536, 512 << 10] {
                    for extra in if t == 10 {
                        vec![&extras[..], &[]]
                    } else {
                        vec![&[] as &[u64]]
                    } {
                        let mut out = Vec::new();
                        let q = advance::decode_with(b, w + 1, w, p, h, extra, |s| {
                            out.extend_from_slice(s)
                        });
                        assert_eq!(
                            q.as_ref().map(|_| &out),
                            want.as_ref(),
                            "{} {} {} {}",
                            t,
                            w,
                            h,
                            p
                        );
                        checked += 1;
                        if let Ok(st) = q {
                            ok += 1;
                            fallback += usize::from(st.fallback);
                            assert_eq!(st.offset_wait_ns, 0);
                            lent += out.len();
                        } else {
                            errors += 1;
                        }
                    }
                }
            }
        }
    }
    println!(
        "cases {} checked {} valid {} valid_fallback {} errors {} lent {}",
        cases.len(),
        checked,
        ok,
        fallback,
        errors,
        lent
    );
}

fn main() {
    let mut args = env::args().skip(1);
    let first = args.next().unwrap();
    if first == "cases" {
        cases();
        return;
    }
    let bytes = fs::read(first).unwrap();
    let plain = fs::read(args.next().unwrap()).unwrap();
    let w: usize = args.next().unwrap().parse().unwrap();
    let copies: usize = args.next().unwrap().parse().unwrap();
    let ring: usize = args.next().unwrap().parse().unwrap();
    let reps: usize = args.next().unwrap().parse().unwrap();
    let arms = args.next().unwrap_or("O0A4P".to_string()).into_bytes();
    let data = bytes.repeat(copies);
    let mut v = Observe::default();
    for _ in 0..copies {
        v.put(&plain);
    }
    let check = v.finish();
    for &c in &arms {
        let mut z = Observe::default();
        let q = go(c, &data, w, ring, |s| {
            let a = z.offset % plain.len();
            assert!(a + s.len() <= plain.len());
            assert_eq!(s, &plain[a..a + s.len()]);
            z.put(s);
        });
        assert!(!q.fallback);
        assert_eq!(z.finish(), check);
    }
    eprintln!("verified each mode, {} bytes, fold {}", check.0, check.1);
    println!("round,order,mode,workers,copies,ring,wall_ns,layout_ns,previews,preview_len,placed,offset_wait_ns,ring_wait_ns,window_wait_ns,deferred,high,bytes,fold,calls");
    for j in 0..reps {
        for h in 0..arms.len() {
            let c = arms[((j % arms.len())
                + if j / arms.len() % 2 == 0 {
                    h
                } else {
                    arms.len() - 1 - h
                })
                % arms.len()];
            let mut z = Observe::default();
            let t = Instant::now();
            let q = go(c, &data, w, ring, |s| z.put(black_box(s)));
            let ns = t.elapsed().as_nanos();
            assert!(!q.fallback);
            assert_eq!(z.finish(), check);
            if c != b'O' {
                assert_eq!(q.placed, 431 * copies as u64);
            }
            if c == b'P' {
                assert_eq!(q.preview_len, 196 * copies);
                assert_eq!(q.previews, 11 * copies);
            }
            println!(
                "{j},{h},{},{w},{copies},{ring},{ns},{},{},{},{},{},{},{},{},{},{},{},{}",
                c as char,
                q.layout_ns,
                q.previews,
                q.preview_len,
                q.placed,
                q.offset_wait_ns,
                q.ring_wait_ns,
                q.window_wait_ns,
                q.deferred,
                q.max_unconsumed,
                check.0,
                check.1,
                z.calls
            );
        }
    }
}
