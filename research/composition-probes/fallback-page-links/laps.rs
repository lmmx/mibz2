//! Exact backward LF excursions. Input records and counts have the Runs
//! trusted tiling invariant. A false return asks for a fresh ordinary fill.
#![forbid(unsafe_code)]

struct Band {
    first: u32,
    dest: u32,
    byte: u8,
    seen: u32,
}

#[inline(never)]
pub(super) fn invert(
    records: &[u16],
    counts: &[u32; 256],
    n: usize,
    p: u32,
    out: &mut Vec<u8>,
) -> bool {
    let mut next = *counts;
    let mut total = 0;
    for f in &mut next {
        let width = *f;
        *f = total;
        total += width;
    }
    let mut bands = Vec::<Band>::with_capacity(records.len());
    let mut pos = 0;
    for &rec in records {
        let c = (rec >> 8) as u8;
        let len = (rec & 255) as u32;
        if bands.last().is_none_or(|last| last.byte != c) {
            bands.push(Band {
                first: pos,
                dest: next[c as usize],
                byte: c,
                seen: u32::MAX,
            });
        }
        pos += len;
        next[c as usize] += len;
    }
    // Reserve at most 16 bytes per record for history on top of the bands.
    // Scanned history also spends a credit, even when no jump is possible.
    let mut credit = (2 * records.len()).min(4096);
    let mut path = Vec::<(u32, u32)>::with_capacity(credit);
    let mut epoch = 0;
    let mut row = p;
    let mut at = n;
    out.clear();
    out.resize(n, 0);
    while at != 0 {
        if credit == 0 {
            return false;
        }
        credit -= 1;
        let b = bands.partition_point(|x| x.first <= row) - 1;
        let prior = bands[b].seen as usize;
        if prior >= epoch && prior < path.len() {
            let lap = &path[prior..];
            let mut times = at / lap.len();
            if times != 0 {
                if lap.len() > credit {
                    return false;
                }
                credit -= lap.len();
                let shift = i64::from(row) - i64::from(lap[0].0);
                for &(r, j) in lap {
                    let idx = j as usize;
                    let room = if shift < 0 {
                        r - bands[idx].first
                    } else {
                        bands.get(idx + 1).map_or(n as u32, |x| x.first) - 1 - r
                    };
                    if shift != 0 {
                        times = times.min(room as usize / shift.unsigned_abs() as usize);
                    }
                    if times == 0 {
                        break;
                    }
                }
                if times != 0 {
                    // Every position remains in its old translation interval
                    // for laps 1..=times. The following row need not do so.
                    row = (i64::from(row) + shift * times as i64) as u32;
                    let mut need = lap.len() * times;
                    let mut ready = lap.len();
                    while need != 0 {
                        let take = ready.min(need);
                        out.copy_within(at..at + take, at - take);
                        at -= take;
                        ready += take;
                        need -= take;
                    }
                    epoch = path.len();
                    continue;
                }
            }
        }
        bands[b].seen = path.len() as u32;
        path.push((row, b as u32));
        at -= 1;
        out[at] = bands[b].byte;
        row = bands[b].dest + (row - bands[b].first);
    }
    // A malformed last column may have a cycle whose length does not divide
    // n. Only a whole number of cycles has the same phase when reversed.
    // Otherwise the ordinary walker repeats the *forward* primary cycle.
    row == p
}
