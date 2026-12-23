/// The selector uses a prefix of the real finder. Prefix probes and
/// suffix probes partition the global q coordinates as (0, end] and
/// (end, last]. A magic straddling the boundary is confirmed on the
/// complete input. No candidate is a certificate of a block.
fn dispatch_list(data: &[u8], workers: usize, reuse: bool) -> Option<Vec<u64>> {
    const SAMPLE_END: usize = 512 * 1024;
    if !(2..=4).contains(&workers)
        || data.len() < 2 << 20
        || !matches!(data, [b'B', b'Z', b'h', b'1'..=b'9', ..])
    {
        return None;
    }
    (data.len() as u64).checked_mul(8)?;
    let mut jobs = Vec::new();
    for i in 0..8 {
        find_blocks(data, i << 16, (i + 1) << 16, &mut jobs);
        if jobs.len() > 64 + SAMPLE_END / 1024 {
            return None;
        }
    }
    let useful = jobs.windows(2)
        .filter(|ab| (4 * 1024 * 8..=128 * 1024 * 8).contains(&(ab[1] - ab[0])))
        .count();
    if useful < 2 * workers {
        return None;
    }
    if reuse {
        remaining(data, workers, SAMPLE_END, jobs)
    } else {
        remaining(data, workers, 0, Vec::new())
    }
}

pub fn prefix(data: &[u8], threads: usize, reuse: bool) -> Result<(Vec<u8>, bool), Error> {
    let route = dispatch_list(data, threads, reuse)
        .and_then(|jobs| assemble(data, threads, jobs, whole::Shape::for_input(data.len())));
    match route {
        Some(out) => Ok((out, true)),
        None => crate::decode_parallel(data, threads).map(|out| (out, false)),
    }
}
