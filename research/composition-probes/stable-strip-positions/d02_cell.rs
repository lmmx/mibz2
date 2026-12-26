// The tape tail has only byte alignment. Split the record into
// next + high half, address + width. All fields are little endian.
struct Cells<'a>(&'a mut [[u8; 8]]);

impl Cells<'_> {
    #[inline(always)]
    fn set(&mut self, id: u32, next: u32, p: u32, n: u32, high: u32) {
        debug_assert!(next < 65536 && p < 1 << 20 && n <= 1008 && high & 65535 == 0);
        let v = u64::from(high | next) | (u64::from(p | (n << 20)) << 32);
        self.0[id as usize] = v.to_le_bytes();
    }
    #[inline(always)]
    fn single(&mut self, id: u32, b: u32, p: u32, w: u32, high: u32) {
        self.set(id, b >> 16, p, w, high);
    }
    #[inline(always)]
    fn consume(&mut self, id: u32, dst: u32) -> (u32, u32, u32, u32) {
        let slot = &mut self.0[id as usize];
        let r = u64::from_le_bytes(*slot);
        *slot = (dst as u64).to_le_bytes();
        (
            (r as u32) & 65535,
            ((r >> 32) as u32) & 0xfffff,
            (r >> 52) as u32,
            (r as u32) & 0xffff0000,
        )
    }
    #[inline(always)]
    fn resolve(&self, key: u32) -> u32 {
        u64::from_le_bytes(self.0[(key & 65535) as usize]) as u32 + (key >> 16)
    }
}
