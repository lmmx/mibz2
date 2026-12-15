//! Work on an entire predicted frame. Each job has both the place to write
//! and all of the positions in the final plan that it must establish.
#![forbid(unsafe_code)]
use super::*;

fn large(data: &[u8], start: u64) -> Option<bool> {
    let mut r = Bits::at(data, start);
    if (r.bits(24), r.bits(24)) != (0x314159, 0x265359) {
        return None;
    }
    r.bits(32);
    if r.bit() {
        return None;
    }
    r.bits(24);
    for _ in 0..r.bits(16).count_ones() {
        r.bits(16);
    }
    r.bits(3);
    let high = r.bits(9);
    (!r.overran()).then_some(high != 0)
}

struct Frame {
    index: usize,
    blocks: usize,
    len: usize,
    prefix: Option<Vec<u8>>,
}

struct Job<'a> {
    index: usize,
    plans: &'a mut [Option<Plan>],
    dst: &'a mut [u8],
}

// Only the actual checked sizes determine slices within a job.
fn job(
    dec: &mut Decoder,
    buf: &mut Buffer,
    data: &[u8],
    bits: &[u64],
    levels: &[u32],
    k: Kernels,
    j: Job<'_>,
) -> Option<()> {
    let mut tail = j.dst;
    for (q, plan) in j.plans.iter_mut().enumerate() {
        let i = j.index + q;
        let p = dec.plan(data, bits[i], levels[i], buf, k)?;
        if p.len == 0 || p.len > tail.len() {
            return None;
        }
        let (out, rest) = tail.split_at_mut(p.len);
        if buf.finish(out, k)? != p.crc {
            return None;
        }
        *plan = Some(p);
        tail = rest;
    }
    tail.is_empty().then_some(())
}

fn attempt(data: &[u8], requested: usize) -> Option<(Vec<u8>, usize)> {
    let workers = requested.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let levels = &decode.levels;
    let k = decode.k;
    let mut plans = vec![None; bits.len()];
    let mut frames: Vec<Frame> = Vec::new();
    let mut total = 0usize;
    let mut pairs = 0;
    let mut buf = Buffer::default();
    let max_size = MAX_OUTPUT.min(data.len().saturating_mul(24));
    for (i, &bit) in bits.iter().enumerate() {
        let big = large(data, bit)?;
        let first = header_level(data, bit).is_some();
        if i == 0 && !first {
            return None;
        }
        if !big && !first {
            let f = frames.last_mut()?;
            if f.blocks != 1 || f.prefix.is_some() {
                return None;
            }
            f.blocks = 2;
            pairs += 1;
            continue;
        }
        let (len, prefix) = if big {
            (100_000 * levels[i] as usize, None)
        } else {
            let p = decode.decoders[0].plan(data, bit, levels[i], &mut buf, k)?;
            if p.len == 0 || p.len > 4096 {
                return None;
            }
            let mut v = vec![0; p.len];
            if buf.finish(&mut v, k)? != p.crc {
                return None;
            }
            plans[i] = Some(p);
            (p.len, Some(v))
        };
        total = total.checked_add(len)?;
        if total > max_size {
            return None;
        }
        frames.push(Frame {
            index: i,
            blocks: 1,
            len,
            prefix,
        });
    }
    if pairs == 0 {
        return None;
    }
    let mut dst = crate::demand_zero::try_zeroed(total)?;
    let mut tail = dst.as_mut_slice();
    let mut remaining = plans.as_mut_slice();
    let mut jobs = Vec::with_capacity(frames.len());
    for f in frames {
        let (out, next) = tail.split_at_mut(f.len);
        tail = next;
        let (owned, next) = remaining.split_at_mut(f.blocks);
        remaining = next;
        if let Some(v) = f.prefix {
            out.copy_from_slice(&v);
        } else {
            jobs.push(Job {
                index: f.index,
                plans: owned,
                dst: out,
            });
        }
    }
    if !remaining.is_empty() || !tail.is_empty() {
        return None;
    }
    let workers = workers.min(jobs.len());
    let ready = Mutex::new(jobs.into_iter());
    let work = |dec: &mut Decoder, buf: &mut Buffer| -> Option<()> {
        loop {
            let pending = ready.lock().ok()?.next();
            let Some(j) = pending else {
                return Some(());
            };
            if job(dec, buf, data, &bits, levels, k, j).is_none() {
                let mut queue = ready.lock().ok()?;
                *queue = Vec::new().into_iter();
                return None;
            }
        }
    };
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for _ in 1..workers {
            handles.push(
                std::thread::Builder::new()
                    .spawn_scoped(scope, || {
                        work(&mut Decoder::default(), &mut Buffer::default())
                    })
                    .ok()?,
            );
        }
        let mut done = work(&mut decode.decoders[0], &mut buf);
        for h in handles {
            done = done.and(h.join().ok().flatten());
        }
        done
    })?;
    drop(ready);
    valid(data, &bits, &plans).then_some((dst, workers))
}

pub fn decode(data: &[u8], threads: usize, workers: usize) -> Result<(Vec<u8>, usize), Error> {
    if let Some(out) = attempt(data, workers) {
        return Ok(out);
    }
    crate::decode_parallel(data, threads).map(|out| (out, 0))
}
