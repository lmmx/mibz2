//! J3. One contiguous spelling, with the initial partial word and one
//! complete terminal cycle. Short or uncovered cycles take the old path.
use super::{Fold, MASK};

impl<const B: u32, const T: u32> Fold<B, T> {
    pub(crate) fn spell(&mut self, out: &mut Vec<u8>) -> bool {
        let n = self.n as usize;
        let head = self.initial.to as usize;
        let mut x = head;
        let mut pos = self.initial.len as usize;
        if pos >= n || self.prog.is_empty() {
            return false;
        }
        let words = &mut self.output.words;
        let end = words.len();
        debug_assert_eq!(end, self.initial.at as usize + pos);
        words.resize(end + 16, 0);
        out.clear();
        out.resize(n + 16, 0);
        out[..pos].copy_from_slice(&words[self.initial.at as usize..end]);
        let mut left = self.prog.len();
        loop {
            let code = self.prog[x];
            x = code as usize & MASK as usize;
            out[pos] = (code >> 56) as u8;
            pos += 1;
            let k = ((code >> 20) & 65535) as usize;
            if k != 0 {
                let j = (code >> 36) as usize & MASK as usize;
                let size = if k <= 16 { 16 } else { k.min(n - pos) };
                out[pos..pos + size].copy_from_slice(&words[j..j + size]);
                pos += k;
            }
            left -= 1;
            if x == head || pos >= n || left == 0 {
                break;
            }
        }
        words.truncate(end);
        if x != head || left != 0 || pos != n + self.initial.len as usize {
            out.clear();
            return false;
        }
        out.truncate(n);
        true
    }
}
