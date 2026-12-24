//! A worked candidate.rs (compile-checked against 10ffe9de12b6): the shipped body behind a
//! wrapper with its own type, the shape a real candidate replaces piece by piece. Everything a
//! Links -> Output body reads is reachable from here (descendants of `open` see its private
//! fields): after `construct`, `self.inner.inv.open` holds the links (`edges[..m]`), the
//! dictionary (`inline16`, `lens`, `spelling`), the RLE1 metadata (`rle_meta`), and
//! `self.inner.built` is `Some((m, root, bits))`. Program's fields are private to
//! `out_tail_tour::program`: a Tour -> Output body adds the accessors it needs there.
use super::{Block, Hole, Shipped, Slot};

#[derive(Default)]
pub struct Candidate {
    inner: Shipped,
}

impl Hole for Candidate {
    type Slot = Slot;

    fn construct(&mut self, b: &Block, s: &mut Slot) -> Option<()> {
        self.inner.construct(b, s)
    }

    fn chase(&mut self, b: &Block, s: &mut Slot) -> Option<usize> {
        let (m, _root, _bits) = self.inner.built?;
        let _links: &[u32] = &self.inner.inv.open.edges[..m];
        let _words = (self.inner.inv.open.lens.len(), self.inner.inv.open.spelling.len());
        self.inner.chase(b, s)
    }

    fn finish(&mut self, s: &Slot, dst: &mut [u8]) -> Option<u32> {
        self.inner.finish(s, dst)
    }
}
