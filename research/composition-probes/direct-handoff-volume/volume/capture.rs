//! A paired capture record for validating the predicted tape size.
#![forbid(unsafe_code)]
use super::{Program, U16_PAGE_BYTES};
use std::cell::Cell;
thread_local! {
    static EVENT: Cell<Option<[usize; 6]>> = const { Cell::new(None) };
}

pub(super) fn begin(scratch: &Vec<u8>, links: usize) {
    let e = [scratch.len(), scratch.capacity(), links, 0, 0, 0];
    EVENT.with(|state| assert!(state.replace(Some(e)).is_none()));
}

pub(super) fn end(scratch: &Vec<u8>, pages: usize) {
    EVENT.with(|state| {
        let mut e = state.take().unwrap();
        assert_eq!(e[3], 0);
        e[3] = pages * U16_PAGE_BYTES;
        e[4] = scratch.len();
        e[5] = scratch.capacity();
        assert!(e[3] > 0 && e[4] >= e[3]);
        state.set(Some(e));
    });
}

impl Program {
    pub(crate) fn scratch_event(success: bool) -> [usize; 6] {
        let value = EVENT.with(Cell::take);
        assert_eq!(success, value.is_some());
        value.unwrap_or_default()
    }
}
