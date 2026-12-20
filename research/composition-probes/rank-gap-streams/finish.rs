// Appended to runs/split16.rs in the disposable export. Keep the raw three
// words, even on the split branch. Only the singleton changes later ranks.
#[inline]
pub(crate) fn finish_rank(
    sr: &mut SplitRuns,
    mut thin_cnt: [u32; 256],
    n: usize,
    p: u32,
) -> Option<(usize, usize)> {
    let raw = &mut sr.raw_strips;
    sr.runs = sr.thin_runs.len() + raw.len();
    let mut equiv = sr.thin_runs.len();
    let mut thick = [0u32; 256];
    let (mut total, mut before) = (0u32, 0u32);
    for r in raw.iter() {
        let w = r.wb >> 8;
        equiv += (w as usize).div_ceil(CAP as usize);
        total += w;
        if r.from + w <= p {
            before += w;
        }
        thick[(r.wb & 255) as usize] += 1;
    }
    let i = raw.partition_point(|r| r.from + (r.wb >> 8) <= p);
    sr.mark = p - before;
    sr.mark_byte = 0;
    if let Some(&r) = raw.get(i).filter(|r| r.from <= p) {
        let c = r.wb & 255;
        let left = p - r.from;
        let right = r.from + (r.wb >> 8) - p - 1;
        let rank = r.from - before;
        sr.mark = rank;
        sr.mark_byte = c as u8;
        let (mut m, mut j) = (0u32, 0);
        while m < rank {
            m += u32::from(sr.thin_runs[j] & 255);
            j += 1;
        }
        assert_eq!(m, rank);
        sr.thin_runs.insert(j, ((c as u16) << 8) | 1);
        thin_cnt[c as usize] += 1;
        total -= 1;
        for later in &mut raw[i + 1..] {
            later.thin_before += u32::from(later.wb & 255 == c);
        }
        if left != 0 {
            raw[i].wb = (left << 8) | c;
        }
        if right != 0 {
            let split = RawStrip {
                from: p + 1,
                thin_before: r.thin_before + 1,
                wb: (right << 8) | c,
            };
            if left == 0 {
                raw[i] = split;
            } else {
                raw.insert(i + 1, split);
                thick[c as usize] += 1;
            }
        }
    }
    sr.thin_cnt = thin_cnt;
    sr.thick = thick;
    sr.ns = raw.len();
    sr.n = n;
    sr.m = n as u32 - total;
    Some((n, equiv))
}
