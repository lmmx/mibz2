"""Put the first sample into the actual bounded candidate list."""

import shutil
from pathlib import Path

from packet import helper, prior

here = Path(__file__).resolve().parent


def patch(src, arm, swap):
    pool = src / "pooled.rs"
    file = src / "pooled/parallel_copy.rs"
    file.parent.mkdir(exist_ok=True)
    shutil.copyfile(prior / file.name, file)
    swap(pool, helper["NEW"], helper["FACTOR"])
    swap(
        src / "stream.rs",
        "const MAX_ITEM: usize =",
        "pub(crate) const MAX_ITEM: usize =",
    )
    swap(
        pool,
        "Bits::at(self.data.as_ref(), bit);",
        "parallel_copy::item_bits(self.data.as_ref(), bit);",
    )
    pool.write_text(pool.read_text() + "\npub mod parallel_copy;\n")
    # Bin includes the same OpenCells control as in the second factorial.
    lib = src / "lib.rs"
    s = lib.read_text()
    start = s.index("pub(crate) fn decode_parallel_shaped(")
    end = s.index("\n}", start) + 2
    matched = (
        s[start:end]
        .replace("pub(crate) fn decode_parallel_shaped(", "fn matched_shaped(")
        .replace("StreamDecoder::new(", "StreamDecoder::workers(")
        .replace("        Kernels::detect(),", "        Kernels::detect(), true,")
    )
    lib.write_text(
        s
        + "\n"
        + matched
        + """
pub fn open_control(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {
    matched_shaped(data,threads,whole::Shape::for_input(data.len()))
}
"""
    )
    # Carry the #3429 metadata bound, failure handling and local stripe loops
    # into the suffix, adjusting the start/end range and initial vector.
    code = file.read_text()
    start = code.index("fn candidates(")
    end = code.index("\n}", start) + 2
    suffix = (
        code[start:end]
        .replace(
            "fn candidates(data: &[u8], workers: usize)",
            "fn remaining(data: &[u8], workers: usize, first: usize, mut out: Vec<u64>)",
        )
        .replace(
            "let stripe = last.div_ceil(workers)",
            "let stripe = (last-first).div_ceil(workers)",
        )
        .replace("(t * stripe).min(last)", "(first + t * stripe).min(last)")
        .replace("((t + 1) * stripe).min(last)", "(first + (t + 1) * stripe).min(last)")
        .replace("        let mut out = Vec::new();", "")
    )
    file.write_text(code + "\n" + suffix + "\n" + (here / "prefix.rs").read_text())
    if arm in ("dispatchslots", "dispatchassist", "dispatchreference"):
        file.write_text(file.read_text() + "\n" + (here / "slots.rs").read_text())
    if arm == "dispatchassist":
        lib.write_text(
            lib.read_text()
            + """
// One process chooses one policy before its only whole-Vec decode.
static HELP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub fn help_controls(mode: usize) {
    assert!(mode <= 2);
    HELP.store(mode, std::sync::atomic::Ordering::Relaxed);
}
"""
        )
        whole = src / "whole.rs"
        swap(
            whole,
            "let (tx, rx) = sync_channel::<Piece<'_>>(shape.copiers.max(1) * 2);",
            """let help = crate::HELP.load(std::sync::atomic::Ordering::Relaxed);
    let depth = if help == 2 { 0 } else { shape.copiers.max(1) * 2 };
    let (tx, rx) = sync_channel::<Piece<'_>>(depth);""",
        )
        swap(
            whole,
            """if let Err(e) = tx.send(p) {
                        // (unreachable while the scope runs, the receiver being alive; kept so
                        // that no piece could go unwritten)""",
            """let sent = if help == 0 {
                        tx.send(p)
                    } else {
                        use std::sync::mpsc::{SendError, TrySendError};
                        tx.try_send(p).map_err(|err| match err {
                            TrySendError::Full(v) | TrySendError::Disconnected(v) => SendError(v),
                        })
                    };
                    if let Err(e) = sent {
                        // A failed submission still owns the whole disjoint piece.
                        // Place it here before consuming any further results.""",
        )
    if arm == "dispatchreference":
        lib.write_text(
            lib.read_text()
            + """
pub fn open_slots(data: &[u8], decoders: usize, copiers: usize) -> Result<Vec<u8>, Error> {
    assert!((2..=3).contains(&decoders) && (1..=2).contains(&copiers));
    let mut shape = whole::Shape::for_input(data.len());
    shape.copiers = copiers;
    matched_shaped(data, decoders, shape)
}
"""
        )
