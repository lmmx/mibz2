#![forbid(unsafe_code)]
// Only the sequential observer enables these counters. The real pool is
// checked separately and must produce the same complete byte sequence.
use std::cell::RefCell;
use std::collections::BTreeMap;

pub type Row = BTreeMap<&'static str, usize>;
thread_local! {
    static EVENTS: RefCell<Option<Row>> = const { RefCell::new(None) };
}

pub fn begin() {
    EVENTS.with(|e| assert!(e.replace(Some(Row::new())).is_none()));
}

pub fn inc(field: &'static str, value: usize) {
    EVENTS.with(|e| {
        if let Some(row) = e.borrow_mut().as_mut() {
            *row.entry(field).or_default() += value;
        }
    });
}

pub fn fold(bytes: usize, k: crate::Kernels) {
    inc("crc_calls", 1);
    inc("crc_bytes", bytes);
    if k.clmul() && bytes >= 128 {
        inc("clmul_calls", 1);
        inc("crc_groups", bytes / 64);
        inc("crc_tail", bytes % 64 + 64);
        inc("crc_steps", bytes / 64 - 1);
    } else {
        inc("crc_tail", bytes);
    }
}

pub fn end() -> Row {
    EVENTS.with(|e| e.take().unwrap())
}
