//! guarded after|before ... : `check` with every buffer of a page or more against a closed page after it, or before it
use cfe_lanes::check::fence::{Guarded, BEFORE};

#[global_allocator]
static ALL: Guarded = Guarded;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    BEFORE.store(a[0] == "before", std::sync::atomic::Ordering::Relaxed);
    cfe_lanes::check::run::<cfe_lanes::tree::Plain>(&a[1..]);
}
