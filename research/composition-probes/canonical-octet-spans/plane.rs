// Bits 63..8 form eight adjacent 7-bit numbers. The low octet is
// outside the mask. ONE marks each unit, TOP each high bit.
const ONE: u64 = 0x0204_0810_2040_8100;
const TOP: u64 = ONE << 6;

#[inline(always)]
fn abnormal(word: u64, below: u64, above: u64) -> u64 {
    // If a lane is below the low limit (<=32), subtraction sets its
    // high bit, even with a borrow from the right. If it is at least
    // the upper limit (>=96), addition clears its high bit, even
    // with a carry. The neighbour may cause an earlier conservative
    // stop but cannot suppress an actual violation.
    let small = word.wrapping_sub(below) & !word;
    let large = !word.wrapping_add(above) & word;
    (small | large) & TOP
}

impl Huff {
    #[inline(never)]
    fn certify(&self) -> Option<(u64, u64)> {
        // Require at least 96 ordinary single-symbol codes of length seven.
        // Check the concrete LUT, including oversubscribed and incomplete
        // tables. The decoder needs no assumption on canonical validity.
        let ordinary = |e: u32| e >> CNT_SH == 1 && e & 63 == 7;
        let mut first = 0;
        while first <= 32 && !ordinary(self.lut[first << 3]) {
            first += 1;
        }
        if first > 32 {
            return None;
        }
        let mut last = first;
        for lane in self.lut[first << 3..].chunks_exact(8) {
            let e = lane[0];
            if !ordinary(e) || !lane.iter().all(|&v| v == e) {
                break;
            }
            last += 1;
        }
        (last - first >= 96).then_some((ONE * first as u64, ONE * (128 - last) as u64))
    }
}
