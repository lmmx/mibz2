// Only lanes 0..w are live. Within one epoch lo+i cannot carry for i<w.
// Later lanes can be arbitrary: the next push starts exactly at lane w.
#[inline(always)]
pub(super) fn packed(dst:&mut [u8],lo:u16) {
    let base=u64::from(lo)*0x0001_0001_0001_0001;
    for i in 0..4 {
        let offs=0x0003_0002_0001_0000+0x0004_0004_0004_0004*i as u64;
        dst[i*8..i*8+8].copy_from_slice(&base.wrapping_add(offs).to_le_bytes());
    }
}
