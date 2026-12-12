#[inline(never)]
fn fold(mut a: u64, bytes: &[u8]) -> u64 {
    let mut words = bytes.chunks_exact(8);
    for w in &mut words {
        a = a.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &x in words.remainder() {
        a = a.wrapping_add(u64::from(x));
    }
    a
}
struct Arena {
    buf: Vec<Loan>,
    tmp: Vec<Scratch>,
}
impl Arena {
    fn new(w: usize) -> Self {
        Self {
            buf: (0..(w * 2).max(1)).map(|_| Loan::default()).collect(),
            tmp: (0..w.max(1)).map(|_| Scratch::default()).collect(),
        }
    }
    fn run(
        &mut self,
        data: &[Item],
        mode: usize,
        group: bool,
        w: usize,
        reference: Option<&[u8]>,
    ) -> (usize, u64, Duration, usize) {
        let k = Kernels::detect();
        let mut groups = vec![];
        let mut i = 0;
        while i < data.len() {
            let mut j = i + 1;
            let mut n = data[i].t.n;
            // Stop immediately after one large block or a full group of runts.
            while group && n < 450000 && j < data.len() {
                n += data[j].t.n;
                j += 1;
            }
            groups.push(&data[i..j]);
            i = j;
        }
        let (mut total, mut sum, mut combined) = (0usize, 0u64, 0u32);
        let mut consume = |batch: &[Item], b: &Loan| {
            let mut from = 0;
            assert_eq!(batch.len(), b.ends.len());
            for (e, &end) in batch.iter().zip(&b.ends) {
                let views = from..end;
                from = end;
                combined = combined.rotate_left(1) ^ e.crc;
                if let Some(end) = e.end {
                    assert_eq!(combined, end);
                    combined = 0;
                }
                for i in views {
                    let bytes = b.w.view(i);
                    if i + 1 < end {
                        debug_assert_eq!(bytes.len() % 8, 0);
                    }
                    if let Some(raw) = reference {
                        let p = total % raw.len();
                        assert!(bytes == &raw[p..p + bytes.len()], "mismatch at {total}");
                    }
                    total += bytes.len();
                    sum = fold(sum, std::hint::black_box(bytes));
                }
            }
        };
        let mut wait = Duration::ZERO;
        if w == 0 {
            for &batch in &groups {
                let b = &mut self.buf[0];
                b.render(batch, mode, &mut self.tmp[0], k);
                consume(batch, b);
            }
        } else {
            std::thread::scope(|s| {
                let mut channels = vec![];
                let mut handles = vec![];
                for (id, (temp, loans)) in self
                    .tmp
                    .iter_mut()
                    .zip(self.buf.chunks_exact_mut(2))
                    .enumerate()
                {
                    let (give, take) = sync_channel::<Loan>(2);
                    let (send, recv) = sync_channel(2);
                    for b in loans {
                        give.send(std::mem::take(b)).unwrap();
                    }
                    channels.push((give, recv));
                    let work = groups.iter().skip(id).step_by(w);
                    handles.push(s.spawn(move || {
                        for &batch in work {
                            let mut b = take.recv().unwrap();
                            b.render(batch, mode, temp, k);
                            send.send(b).unwrap();
                        }
                        [take.recv().unwrap(), take.recv().unwrap()]
                    }));
                }
                for (i, &batch) in groups.iter().enumerate() {
                    let (give, recv) = &channels[i % w];
                    let now = Instant::now();
                    let b = recv.recv().unwrap();
                    wait += now.elapsed();
                    consume(batch, &b);
                    give.send(b).unwrap();
                }
                for (h, b) in handles.into_iter().zip(self.buf.chunks_exact_mut(2)) {
                    let [x, y] = h.join().unwrap();
                    b[0] = x;
                    b[1] = y;
                }
            });
        }
        assert_eq!(combined, 0);
        (total, sum, wait, groups.len())
    }
}
