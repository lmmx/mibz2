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

#[cfg(test)]
mod tests {
    use super::*;

    /// Native and Miri: the empty, small and page-crossing results are fully initialized
    /// with len == cap, usable and freed as ordinary Vecs, and a layout the allocator
    /// bound refuses is `None`, not a panic.
    #[test]
    fn miri_try_zeroed_is_fully_initialized_and_ordinary() {
        assert_eq!(try_zeroed(0), Some(Vec::new()));
        for n in [1usize, 7, 4096, 4097, 70_000] {
            let mut v = try_zeroed(n).expect("small allocation");
            assert_eq!((v.len(), v.capacity()), (n, n));
            assert!(v.iter().all(|&b| b == 0));
            v[n - 1] = 0xa5;
            v.push(1);
            v.truncate(n / 2 + 1);
            v.shrink_to_fit();
            assert_eq!(v.len(), n / 2 + 1);
        }
        assert!(try_zeroed(isize::MAX as usize + 1).is_none());
        assert!(try_zeroed(usize::MAX).is_none());
    }
}
