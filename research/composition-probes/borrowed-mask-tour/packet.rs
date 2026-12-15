/// RLE2 row count up to the admission limit. Symbol 256 is a literal, and
/// so is its compact placeholder. Long runs fail before the shift can wrap.
fn small_tail(bytes: &[u8]) -> bool {
    let mut rows = 0usize;
    let mut bit = 1;
    for &c in bytes {
        if c <= 1 {
            rows += (usize::from(c) + 1) * bit;
            bit *= 2;
        } else {
            rows += 1;
            bit = 1;
        }
        if rows > 4096 {
            return false;
        }
    }
    true
}

static PACKETS: AtomicBool = AtomicBool::new(false);

/// Process-wide switch, set once before starting a trial.
pub fn set_packets(on: bool) {
    PACKETS.store(on, Ordering::Relaxed);
}

// Level 0 is impossible. It names a guessed follower that has no job of
// its own. If the verifier ever asks for this job, abandon the speculation.
fn mark_pairs(data: &[u8], cands: &[u64], levels: &mut [u32]) {
    if !PACKETS.load(Ordering::Relaxed) {
        return;
    }
    for i in 1..cands.len() {
        let end = cands.get(i + 1).copied().unwrap_or(data.len() as u64 * 8);
        if levels[i - 1] != 0 && end - cands[i] <= 8192 && header_level(data, cands[i]).is_none() {
            levels[i] = 0;
        }
    }
}
