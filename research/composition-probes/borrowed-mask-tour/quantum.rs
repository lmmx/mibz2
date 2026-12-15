
// Derived from packed32-limit-l2-overlay-open's chase_batch_const. The
// absorbing sentinel lets us drop the cross-lane hit reduction altogether.
#[inline(never)]
fn quantum<const B: u32>(
    links: &[u32],
    state: &mut [u32; LANES],
    batch: &mut [[u16; QUANTUM]; LANES],
) {
    let mask = (1 << B) - 1;
    let table = &links[..=mask as usize];
    let mut s = *state;
    for step in 0..QUANTUM {
        for lane in 0..LANES {
            let x = s[lane];
            batch[lane][step] = (x >> B) as u16;
            s[lane] = table[(x & mask) as usize];
        }
    }
    *state = s;
}
