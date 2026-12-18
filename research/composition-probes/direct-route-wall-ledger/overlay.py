"""Apply the wall-ledger instrumentation overlay to a mibz2 tree (research only).

Usage: python3 overlay.py TREE

Edits src/placed/contiguous.rs (per-worker job timeline, take() time, per-thread
rusage) and appends ledger.rs into src/placed/contiguous/budget.rs's directory as a
child module of budget, exposing `placed::contiguous::budget::ledger::attempt`.
Exact-string edits only; any miss aborts.
"""

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def edit(text, old, new, count=1):
    n = text.count(old)
    if n != count:
        raise SystemExit(f"overlay: expected {count} match(es), found {n}: {old[:60]!r}")
    return text.replace(old, new)


def main():
    tree = Path(sys.argv[1])
    c = tree / "src/placed/contiguous.rs"
    t = c.read_text()
    t = edit(
        t,
        "struct Decoder {\n    scratch: Scratch<OpenCells>,\n    scan: ScanScratch,\n    syms: SymBuf,\n}",
        "struct Decoder {\n    scratch: Scratch<OpenCells>,\n    scan: ScanScratch,\n    syms: SymBuf,\n"
        "    events: Vec<(u8, u32, u64, u64)>,\n    usage: budget::ledger::Usage,\n}",
    )
    t = edit(
        t,
        """        while let Some(job) = self.take() {
            match job {
                Work::Plan(i, mut buf) => {
                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;""",
        """        let u0 = budget::ledger::Usage::thread();
        let out = self.worker_inner(data, bits, levels, k, decoder);
        decoder.usage = budget::ledger::Usage::thread().minus(u0);
        out
    }

    fn worker_inner(
        &self,
        data: &[u8],
        bits: &[u64],
        levels: &[u32],
        k: Kernels,
        decoder: &mut Decoder,
    ) -> Option<()> {
        use budget::ledger::now;
        loop {
            let w0 = now();
            let job = self.take();
            decoder.events.push((2, 0, w0, now()));
            let Some(job) = job else { break };
            match job {
                Work::Plan(i, mut buf) => {
                    let p0 = now();
                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                    decoder.events.push((0, i as u32, p0, now()));""",
    )
    t = edit(
        t,
        """                Work::Finish(buf, dst, stored) => {
                    if buf.finish(dst, k)? != stored {
                        return None;
                    }""",
        """                Work::Finish(buf, dst, stored) => {
                    let f0 = now();
                    let n = dst.len() as u32;
                    if buf.finish(dst, k)? != stored {
                        return None;
                    }
                    decoder.events.push((1, n, f0, now()));""",
    )
    t = edit(t, "pub(crate) mod budget;", "#[doc(hidden)]\npub mod budget;")
    c.write_text(t)
    b = tree / "src/placed/contiguous/budget.rs"
    bt = b.read_text()
    bt = edit(bt, "fn budget(data: &[u8]", "pub(crate) fn budget(data: &[u8]")
    bt += "\n#[doc(hidden)]\npub mod ledger;\n"
    b.write_text(bt)
    (tree / "src/ledger_ffi.rs").write_text((HERE / "ledger_ffi.rs").read_text())
    lib = tree / "src/lib.rs"
    lt = lib.read_text()
    lt = edit(lt, "pub mod placed;", "pub mod placed;\n#[doc(hidden)]\npub mod ledger_ffi;")
    lib.write_text(lt)
    (tree / "src/placed/contiguous/budget").mkdir(exist_ok=True)
    (tree / "src/placed/contiguous/budget/ledger.rs").write_text(
        (HERE / "ledger.rs").read_text()
    )


if __name__ == "__main__":
    main()
