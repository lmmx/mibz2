// A cell is (source, old bottom, old width, high). Use a whole
// four-word replacement for intersections requiring a split.
struct Cells<'a>(&'a mut [[u32; 4]]);

impl Cells<'_> {
    #[inline(always)]
    fn set(&mut self, id: u32, next: u32, p: u32, n: u32, high: u32) {
        self.0[id as usize] = [p, next << 16, n, high];
    }
    #[inline(always)]
    fn single(&mut self, id: u32, _b: u32, p: u32, _w: u32, high: u32) {
        let rec = &mut self.0[id as usize];
        rec[0] = p;
        rec[3] = high;
    }
    #[inline(always)]
    fn consume(&mut self, id: u32, dst: u32) -> (u32, u32, u32, u32) {
        let row = &mut self.0[id as usize];
        let [p, b, n, hi] = *row;
        row[0] = dst;
        (b >> 16, p, n, hi)
    }
    #[inline(always)]
    fn resolve(&self, key: u32) -> u32 {
        self.0[(key & 65535) as usize][0] + (key >> 16)
    }
}
