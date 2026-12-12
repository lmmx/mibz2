// Use the same two-loan per worker, ordered, grouped delivery pattern
// as the inverse-design ownership test, with a common consumer.
use super::{Form, Item};
use mibz2::Kernels;
use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Loan {
    out: Vec<u8>,
    ends: Vec<usize>,
}
#[derive(Default)]
struct Tmp {
    raw: Vec<u8>,
    runs: Vec<(u32, u8, u8)>,
    stage: Vec<u8>,
}
impl Loan {
    fn fill(&mut self, items: &[Item], tmp: &mut Tmp, k: Kernels) {
        self.ends.clear();
        let mut base = 0;
        for x in items {
            let mut verified = None;
            let out = &mut self.out;
            match &x.form {
                Form::Stock(t) if base == 0 => {
                    t.render(out, 0);
                    verified =
                        Some(mibz2::finish_lap(out, &mut tmp.runs, &mut tmp.stage, k).unwrap());
                }
                Form::Stock(t) => {
                    t.render(&mut tmp.raw, 0);
                    out.truncate(base);
                    mibz2::rle::unrle(&tmp.raw, out, k).unwrap();
                }
                Form::Edit(t) => t.render(out, base),
                Form::Cursor(t, c) => c.direct_into(t, out, base),
                Form::Variable(t) => t.render::<0, 32>(out, base),
                Form::A(t) => t.render::<16, 32>(out, base),
                Form::B(t) => t.render::<24, 32>(out, base),
                Form::C(t) => t.render::<24, 48>(out, base),
                Form::D(t) => t.render::<32, 64>(out, base),
                Form::Bytes(t) => {
                    out.resize(base + t.len(), 0);
                    out[base..].copy_from_slice(t);
                }
            }
            assert_eq!(
                verified.unwrap_or_else(|| mibz2::crc::crc32(&out[base..], k)),
                x.crc
            );
            base = out.len();
            self.ends.push(base);
        }
    }
}
#[inline(never)]
fn fold(mut z: u64, bytes: &[u8]) -> u64 {
    let mut words = bytes.chunks_exact(8);
    for w in &mut words {
        z = z.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &b in words.remainder() {
        z = z.wrapping_add(b as u64);
    }
    z
}

#[derive(Default)]
pub struct Pool {
    buf: Vec<Loan>,
    tmp: Vec<Tmp>,
}
impl Pool {
    pub fn new(w: usize) -> Self {
        Self {
            buf: (0..(w * 2).max(1)).map(|_| Loan::default()).collect(),
            tmp: (0..w.max(1)).map(|_| Tmp::default()).collect(),
        }
    }
    pub fn run(
        &mut self,
        data: &[Item],
        w: usize,
        raw: Option<&[u8]>,
    ) -> (u64, usize, usize, Duration, usize) {
        let k = Kernels::detect();
        let mut groups = vec![];
        let mut i = 0;
        while i < data.len() {
            let mut j = i + 1;
            let mut n = data[i].encoded;
            while n < 450000 && j < data.len() {
                n += data[j].encoded;
                j += 1;
            }
            groups.push(&data[i..j]);
            i = j;
        }
        let (mut sum, mut total, mut count, mut crc) = (0u64, 0, 0, 0u32);
        let mut consume = |q: &[Item], loan: &Loan| {
            assert_eq!(q.len(), loan.ends.len());
            let mut from = 0;
            for (x, &end) in q.iter().zip(&loan.ends) {
                let a = &loan.out[from..end];
                assert_eq!(a.len(), x.decoded);
                crc = crc.rotate_left(1) ^ x.crc;
                if let Some(expected) = x.end {
                    assert_eq!(crc, expected);
                    crc = 0;
                }
                if let Some(refs) = raw {
                    let p = total % refs.len();
                    assert_eq!(a, &refs[p..p + a.len()]);
                }
                sum = fold(sum, std::hint::black_box(a));
                from = end;
                total += a.len();
                count += 1;
            }
        };
        let mut waited = Duration::ZERO;
        if w == 0 {
            for &q in &groups {
                self.buf[0].fill(q, &mut self.tmp[0], k);
                consume(q, &self.buf[0]);
            }
        } else {
            std::thread::scope(|s| {
                let mut chan = vec![];
                let mut hs = vec![];
                for (i, (tmp, bufs)) in self
                    .tmp
                    .iter_mut()
                    .zip(self.buf.chunks_exact_mut(2))
                    .enumerate()
                {
                    let (give, take) = sync_channel::<Loan>(2);
                    let (send, recv) = sync_channel(2);
                    for x in bufs {
                        give.send(std::mem::take(x)).unwrap();
                    }
                    chan.push((give, recv));
                    let work = groups.iter().skip(i).step_by(w);
                    hs.push(s.spawn(move || {
                        for &q in work {
                            let mut x = take.recv().unwrap();
                            x.fill(q, tmp, k);
                            send.send(x).unwrap();
                        }
                        [take.recv().unwrap(), take.recv().unwrap()]
                    }));
                }
                for (j, &q) in groups.iter().enumerate() {
                    let (give, recv) = &chan[j % w];
                    let start = Instant::now();
                    let x = recv.recv().unwrap();
                    waited += start.elapsed();
                    consume(q, &x);
                    give.send(x).unwrap();
                }
                for (bufs, h) in self.buf.chunks_exact_mut(2).zip(hs) {
                    let [x, y] = h.join().unwrap();
                    bufs[0] = x;
                    bufs[1] = y;
                }
            });
        }
        assert_eq!(crc, 0);
        (sum, total, count, waited, groups.len())
    }
}
