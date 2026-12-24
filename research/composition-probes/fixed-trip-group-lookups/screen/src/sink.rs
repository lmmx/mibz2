//! `SymBuf` and its `SymSink` impl, verbatim from src/block.rs at a3dff72abe.
use crate::a::huff::SymSink;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SymBuf {
    pub(crate) bytes: Vec<u8>,
    pub(crate) pos256: Vec<u32>,
}

impl SymSink for SymBuf {
    #[inline(always)]
    fn append_chunk(&mut self, chunk: &[u8], pos: &[u16]) {
        let base = self.bytes.len();
        self.bytes.extend_from_slice(chunk);
        for &p in pos {
            let at = base + p as usize;
            self.bytes[at] = 255;
            self.pos256.push(at as u32);
        }
    }

    /// `EOB` is implicit at `bytes.len()`
    #[inline(always)]
    fn push_end(&mut self, _eob: u16) {}
}
