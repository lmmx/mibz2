// Only for the ordinal overlay. Arithmetic eligibility of a deferred
// Program is decided with the same number of sealed words as in stock.
// The actual code range must ALSO fit bits and the reserved tour sentinel.
// This function is never used to enter the actual four-lane walker.
#[inline]
pub(super) fn construction_words(o: &Kernel, rows: u32, bits: u32) -> usize {
    let layout = &o.rle_meta.layout;
    let count_now = o.lens.len();
    if o.rle_meta.enabled && layout.first == SLOTS {
        let n = layout.forward.len();
        debug_assert!(n <= count_now);
        debug_assert!(count_now <= (u32::MAX >> bits).min(u16::MAX as u32) as usize);
        #[cfg(feature = "sq-count")]
        if !super::lanes::fits(false, count_now, rows, bits)
            && super::lanes::fits(false, n, rows, bits)
        {
            count("construction_restored", 1);
        }
        n
    } else {
        let _ = rows;
        count_now
    }
}
