//! Instrumentation sink for the performance-model counts (research/performance-model).
//! Compiled only with the `pm` feature, added in a throwaway worktree; never committed to src/.
//! Every hook only records; none changes control flow or data.
use std::sync::Mutex;

#[derive(Clone, Debug, Default)]
pub struct Rec {
    pub kernel: String,
    pub route: String,
    pub n: usize,
    pub records: usize,
    pub m: usize,
    pub thick: usize,
    pub bands: usize,
    pub words: usize,
    pub table_bytes: usize,
    pub steps: usize,
    pub open_nodes: usize,
    pub runs: usize,
    pub lanes: u8,
}

pub static SINK: Mutex<Vec<Rec>> = Mutex::new(Vec::new());

/// A leaf kernel was entered on a block of `n` rows (`records` run records, 0 on the column route)
pub fn begin(kernel: &str, route: &str, n: usize, records: usize) {
    SINK.lock().unwrap().push(Rec { kernel: kernel.into(), route: route.into(), n, records, ..Default::default() });
}

/// The open kernel finished a block with these construction counts
#[allow(clippy::too_many_arguments)]
pub fn open(n: usize, records: usize, m: usize, thick: usize, bands: usize, words: usize, table_bytes: usize, steps: usize, open_nodes: usize, runs: usize) {
    let mut s = SINK.lock().unwrap();
    // the walk's lane record (pushed by `lanes` during the walk) belongs to this block
    let lanes = match s.last() {
        Some(r) if r.kernel == "walk" => s.pop().map(|r| r.lanes).unwrap_or(0),
        _ => 0,
    };
    s.push(Rec { kernel: "open".into(), route: "runs".into(), n, records, m, thick, bands, words, table_bytes, steps, open_nodes, runs, lanes });
}

/// The open walk chose `l` concurrent chains (1: one cursor; 2: two XOR cursors; 4: four lanes)
pub fn lanes(l: u8) {
    SINK.lock().unwrap().push(Rec { kernel: "walk".into(), lanes: l, ..Default::default() });
}

/// A router's decision (0.5.28 `SeqRouted`)
pub fn decision(route: &str, n: usize, records: usize) {
    SINK.lock().unwrap().push(Rec { kernel: "route".into(), route: route.into(), n, records, ..Default::default() });
}

pub fn take() -> Vec<Rec> {
    std::mem::take(&mut *SINK.lock().unwrap())
}
