// u16::MAX names a continuation. Otherwise the second byte
// length can win only through an actual next code on this page.
pub(in crate::open) struct Front {
    pub(super) bytes: [u8; HEAD],
    pub(super) key: u16,
    pub(super) sizes: [u8; 2],
}

const LOOK: bool = SQ_LOOK;

#[inline(always)]
fn peek(raw: &[u8]) -> u16 {
    raw.first_chunk::<2>()
        .map_or(u16::MAX, |a| u16::from_le_bytes(*a))
}
