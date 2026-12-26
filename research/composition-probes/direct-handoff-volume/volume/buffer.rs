//! Private witness after successful planning. Never holds the queue lock.
#![forbid(unsafe_code)]
use super::{Buffer, Plan, Run, Work};
use crate::open::Program;
use std::mem::{size_of, size_of_val};

pub(super) fn headers() {
    println!(
        "layout buffer {} plan {} pending {} optional_plan {} work {} program {} run {}",
        size_of::<Buffer>(),
        size_of::<Plan>(),
        size_of::<Option<Buffer>>(),
        size_of::<Option<Plan>>(),
        size_of::<Work<'_>>(),
        size_of::<Program>(),
        size_of::<Run>()
    );
}

pub(super) fn see(buf: &Buffer, plan: Plan) -> String {
    let p = buf.program.as_deref();
    let live = buf.settled_crc.is_none() && p.is_some_and(|p| p.len != 0);
    if live {
        assert_eq!(p.unwrap().len, plan.len);
    }
    let stock = Program::handoff_volume(p, &buf.pre, live);
    let pre = if live { 0 } else { buf.pre.len() };
    let runs = if live || buf.settled_crc.is_some() {
        0
    } else {
        size_of_val(&buf.runs[..])
    };
    let cap = buf.pre.capacity() + buf.runs.capacity() * size_of::<Run>();
    let [tape, paged, next, segments, slots, widths, long, used, header_cap, dict_cap] = stock;
    assert!(pre + runs + paged <= cap && next + segments <= header_cap);
    assert!(slots + widths + long <= dict_cap);
    format!("{tape} {paged} {next} {segments} {slots} {widths} {long} {used} {pre} {runs} {cap} {header_cap} {dict_cap}")
}
