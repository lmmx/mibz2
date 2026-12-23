//! One-thread diagnostic state. The worker owns only the current unsettled extent.
//! The marker index is relative to the start of that extent.
#![forbid(unsafe_code)]
use crate::panel;
use std::cell::{Cell, RefCell};

#[derive(Default)]
struct Clean {
    word: Vec<u8>,
    groups: Vec<u8>,
    at: usize,
    check: bool,
    ledger: [usize; 4],
}

thread_local! {
    static IN_SPLIT: Cell<bool> = const {Cell::new(false)};
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static DATA: RefCell<Clean> = RefCell::default();
    static TALLY: Cell<[usize;3]> = const { Cell::new([0;3]) };
}

pub(crate) struct Scope;

impl Drop for Scope {
    fn drop(&mut self) {
        IN_SPLIT.set(false);
        if ENABLED.replace(false) && panel::checking() {
            DATA.with_borrow(|s| panel::ledger(s.ledger));
        }
    }
}

pub(crate) fn scope() -> Scope {
    assert!(!active());
    assert!(!IN_SPLIT.replace(true));
    Scope
}
pub(crate) fn begin() {
    // This builder is also called during ordinary CAP=127 fallback.
    if IN_SPLIT.get() && panel::selected() {
        DATA.with_borrow_mut(|s| {
            s.word.clear();
            s.groups.clear();
            s.at = 0;
            s.ledger = [0; 4];
            s.check = panel::checking();
        });
        ENABLED.set(true);
    }
}
#[inline(always)]
pub(crate) fn active() -> bool {
    ENABLED.get()
}

// A zero byte of the OR marks an all-equal four-byte window.
// Only the existence of a zero byte is queried.
#[inline(always)]
fn hit(bytes: &[u8]) -> bool {
    let bytes = &bytes[..11];
    let w = |i| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let x = (w(0) ^ w(1)) | (w(2) ^ w(3)) | (w(0) ^ w(2));
    x.wrapping_sub(0x0101010101010101) & !x & 0x8080808080808080 != 0
}
fn has_quartet(bytes: &[u8]) -> bool {
    if bytes.len() < 11 {
        return crate::crc::has_rle1_quartet(bytes);
    }
    let end = bytes.len() - 11;
    let mut i = 0;
    while i < end {
        if hit(&bytes[i..]) {
            return true;
        }
        i += 8;
    }
    hit(&bytes[end..])
}
#[inline(always)]
pub(crate) fn certify(code: u32, word: &[u8]) {
    if active() {
        DATA.with_borrow_mut(|s| {
            let i = code as usize;
            if s.word.len() <= i {
                s.word.resize(i + 1, 0);
            }
            let clean = !has_quartet(word);
            s.word[i] = u8::from(clean);
            if s.check {
                assert_eq!(
                    clean,
                    !word
                        .windows(4)
                        .any(|q| q[0] == q[1] && q[1] == q[2] && q[2] == q[3])
                );
                s.ledger[0] += 1;
                s.ledger[1] += word.len();
            }
        });
    }
}
#[inline(always)]
pub(crate) fn visit(code: usize, start: usize, end: usize) {
    if active() {
        DATA.with_borrow_mut(|s| {
            if s.check {
                s.ledger[2] += 1;
            }
            // A grant is local to this occurrence. Leave both three-byte seams.
            if end - start >= 70 && s.word[code] != 0 {
                let lo = (start + 3 - s.at).div_ceil(64);
                let hi = (end - 3 - s.at) / 64;
                if lo < hi {
                    if s.groups.len() < hi {
                        s.groups.resize(hi, 0);
                    }
                    s.groups[lo..hi].fill(1);
                    if s.check {
                        let mut t = TALLY.get();
                        t[0] += hi - lo;
                        TALLY.set(t);
                    }
                }
            }
        });
    }
}

// The old unsettled suffix has been committed or rewritten, so no
// certificate survives. Deferred pages never call this function.
pub(crate) fn committed(at: usize) {
    if active() {
        DATA.with_borrow_mut(|s| {
            if s.check {
                s.ledger[3] = s.ledger[3].max(s.word.capacity() + s.groups.capacity());
            }
            s.groups.clear();
            s.at = at;
        });
    }
}

pub(crate) fn with_groups<R>(f: impl FnOnce(&[u8]) -> R) -> R {
    if !active() {
        return f(&[]);
    }
    DATA.with_borrow(|s| f(&s.groups))
}

#[inline(always)]
pub(crate) fn skip(marks: &[u8], b: usize, data: &[u8]) -> bool {
    if marks.get(b) != Some(&1) {
        return false;
    }
    if panel::checking() {
        // A marked group can participate in a hit as far as two equality
        // comparisons either side. Verify the expanded byte interval too.
        let i = b * 64;
        let lo = i - 2;
        let hi = (i + 67).min(data.len());
        assert!(!crate::crc::has_rle1_quartet(&data[lo..hi]));
        let mut t = TALLY.get();
        t[1] += 1;
        TALLY.set(t);
    }
    true
}
pub(crate) fn report() {
    let [issued, used, _] = TALLY.get();
    eprintln!("clean groups aligned {issued}, skipped at CRC {used}");
}
