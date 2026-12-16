//! One fallible, fully initialized, globally allocated byte vector.
//! Separate from the entirely safe parser and placement machinery.

use std::alloc::{alloc_zeroed, Layout};

pub(crate) fn try_zeroed(n: usize) -> Option<Vec<u8>> {
    if n == 0 {
        return Some(Vec::new());
    }
    let layout = Layout::array::<u8>(n).ok()?;
    // SAFETY: layout describes n nonzero bytes with alignment one. The
    // checked Layout bounds n by isize::MAX. No reference exists yet.
    let p = unsafe { alloc_zeroed(layout) };
    if p.is_null() {
        return None;
    }
    // SAFETY: this is the unique, as-yet-unowned result of the global
    // allocator with exactly Vec<u8>'s layout for capacity n. Zero is
    // valid for u8, all n bytes are initialized, len == cap. No call
    // between allocation and this transfer can panic or free p. Only
    // the Vec owns it after the transfer, including on unwind.
    Some(unsafe { Vec::from_raw_parts(p, n, n) })
}
