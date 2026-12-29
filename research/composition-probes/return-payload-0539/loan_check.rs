// Review only. No timing in this executable.
thread_local! {
    static STEP:std::cell::Cell<u8>=const {std::cell::Cell::new(0)};
    static TAKEN:std::cell::Cell<usize>=const {std::cell::Cell::new(0)};
    static REFRESH:std::cell::Cell<usize>=const {std::cell::Cell::new(0)};
}
fn refused(step: u8) -> bool {
    STEP.with(|s| s.get() == step)
}
fn refuse_now(step: u8, links: &mut [u32]) -> bool {
    if !refused(step) {
        return false;
    }
    // All symbols have been released. The best possible stale copy
    // of the buffer is now completely useless for the recovery.
    links.fill(0xa5a5a5a5);
    true
}
fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    let data = std::fs::read(dir.join("train.bz2")).unwrap();
    let want = std::fs::read(dir.join("train.ref")).unwrap();
    placed::contiguous::inspect_loans(&data, &want);
}
