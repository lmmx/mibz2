// A sample is a proposal. Only equality with the next post-edit
// code on this same page can commit the extra bytes.
#[inline(always)]
fn propose(
    p: &Program,
    slot: &[u8; INLINE],
    tape: usize,
    links: &[u32],
    bits: u32,
    room: &mut [u8],
) -> Option<(u16, usize)> {
    let pos = u32::from_le_bytes(slot[8..12].try_into().unwrap()).checked_sub(1)?;
    count("sample_rows", 1);
    let y = *links.get(pos as usize)? & ((1u32 << bits) - 1);
    let id = *links.get(y as usize)? >> bits;
    let target = p.slots.get(id as usize)?;
    let w = *p.widths.get(id as usize)?;
    let data = if w == LONG {
        count("first_probe_long", 1);
        let (at, end) = extent(target);
        p.long[..tape].get(at..end)?
    } else {
        target.get(..w as usize)?
    };
    let n = data.len();
    if n == 0 || n > room.len() {
        return None;
    }
    // All codes on a certified tape are strictly below u16::MAX.
    // No live short uses code 0, including the empty alias at 256.
    let id = u16::try_from(id).ok()?;
    if id == 0 || id == u16::MAX {
        return None;
    }
    room[..n].copy_from_slice(data);
    count("candidate_count", 1);
    count("candidate_bytes", n);
    count("long_pieces", usize::from(n > INLINE));
    Some((id, n))
}
