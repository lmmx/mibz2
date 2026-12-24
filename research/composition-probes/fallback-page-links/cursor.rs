const STEP: u64 = 0x10000100001;
const ADD: [u64; 128] = {
    let mut a = [0; 128];
    let mut i = 0;
    while i < 128 {
        a[i] = i as u64 * STEP;
        i += 1;
    }
    a
};

// low 60 bits = [d,d+1,d+2]. The next 60 bits are this + 3*STEP.
// An odd address preserves the preceding four bits.
#[inline(always)]
fn put(t: &mut [u8], r: u32, mut value: u64, mut before: u64, mut width: u32) {
    let mut at = offset(r);
    let s = (r & 1) * 4;
    loop {
        let lo = ((value | ((value + 3 * STEP) << 60)) << s) | (before & ((1 << s) - 1));
        let hi = (value + 3 * STEP) >> (4 - s);
        let pair = &mut t[at..at + 16];
        pair[..8].copy_from_slice(&lo.to_le_bytes());
        pair[8..].copy_from_slice(&hi.to_le_bytes());
        if width <= 6 {
            break;
        }
        width -= 6;
        value += 6 * STEP;
        before = (value - 1) >> 16;
        at += 15;
    }
}

fn fill(t: &mut [u8], records: &[u16], next: &[u32; 256], ends: &[u32; 256], gaps: &[u32; 256]) {
    let mut cur = next.map(|n| u64::from(n) * STEP + (1 << 20) + (2 << 40));
    let mut f = 0;
    let mut pos = 0;
    let mut prev = 0;
    let mut boundary = ends[0];
    let mut gap = 0;
    for &z in records {
        let c = (z >> 8) as usize;
        let len = u32::from(z & 127);
        let mut d = cur[c];
        let stop = d + ADD[len as usize];
        cur[c] = stop;
        let end = pos + len;
        while end > boundary {
            if pos < boundary {
                put(t, pos + gap, d, prev, boundary - pos);
                d += u64::from(boundary - pos) * STEP;
                pos = boundary;
            }
            f += 1;
            boundary = ends[f];
            gap = gaps[f];
        }
        put(t, pos + gap, d, prev, end - pos);
        prev = (stop - 1) >> 16;
        pos = end;
    }
}

#[inline(always)]
fn read_nibbles(t: &[u8], x: u32) -> u32 {
    let i = (x >> 1) as usize;
    (u32::from_le_bytes(t[i..i + 4].try_into().unwrap()) >> ((x & 1) * 4)) & MASK
}
