#![forbid(unsafe_code)]
#[derive(Default)]
pub struct Book {
    pub small: Vec<u8>,
    pub body: Vec<u8>,
    pub pairs: Vec<[u32; 2]>,
    pub to: Vec<usize>,
    pub top: usize,
    pub far: usize,
    pub end: usize,
}
impl Book {
    pub fn clear(&mut self) {
        self.small.clear();
        self.body.clear();
        self.pairs.clear();
        self.to.clear();
        self.top = 0;
        self.far = 0;
        self.end = 0;
    }
    #[inline(always)]
    pub fn add<const D: usize>(&mut self, w: &[u8], previous: Option<u32>) -> usize {
        let n = w.len();
        let key;
        if n > 0 && n < 16 {
            // First valid residue after committed bytes. The over-read
            // at key is always within the initialized guard.
            key = self.end + (n.wrapping_sub(self.end) & 15);
            self.end = key + n;
            self.small.resize(key + 16, 0);
            self.small[key..self.end].copy_from_slice(w);
        } else if D == 1 {
            let pos = (self.body.len() + 63) & !63;
            key = pos / 4;
            self.body.resize(pos, 0);
            self.body.extend_from_slice(&(n as u32).to_le_bytes());
            self.body.extend_from_slice(w);
            self.far += 1;
        } else {
            assert_eq!(D, 2);
            key = self.pairs.len() * 16;
            let p = previous.unwrap_or_else(|| {
                let p = self.body.len() as u32;
                self.body.extend_from_slice(w);
                p
            });
            self.pairs.push([p, p + n as u32]);
            self.far += 1;
        }
        self.top = self.top.max(key);
        self.to.push(key);
        key
    }
    pub fn view<const D: usize>(&self, k: usize) -> &[u8] {
        let width = k & 15;
        if width != 0 {
            &self.small[k..k + width]
        } else if D == 1 {
            let p = k * 4;
            let n = u32::from_le_bytes(self.body[p..p + 4].try_into().unwrap()) as usize;
            &self.body[p + 4..p + 4 + n]
        } else {
            let [from, to] = self.pairs[k >> 4];
            &self.body[from as usize..to as usize]
        }
    }
}
