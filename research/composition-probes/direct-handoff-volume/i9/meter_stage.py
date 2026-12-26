#!/usr/bin/env python3
"""Install the separate measurement hooks on a pinned stage, refusing marker drift."""

from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from stage import once  # noqa: E402


def ledger(tree, logical=False):
    placed = tree / "src" / "placed"
    root = placed / "contiguous"
    meter = (HERE / "meter.rs").read_text()
    if logical:
        # VM check only, a sequentially consistent logical ordering, never elapsed time.
        meter = once(
            meter,
            "    ticks(Instant::now())",
            """    use std::sync::atomic::{AtomicU64, Ordering};
    static ORDER: AtomicU64 = AtomicU64::new(0);
    ORDER.fetch_add(1, Ordering::SeqCst)""",
        )
    (root / "meter.rs").write_text(meter)

    path = placed / "contiguous.rs"
    s = path.read_text()
    s += "\n#[doc(hidden)]\npub mod meter;\n"
    s = once(
        s,
        "let scan = |i: usize| {",
        """let scan = |i: usize| {
        let begin = meter::stamp();""",
    )
    s = once(
        s, "        Some(v)\n    };", "        meter::scanned(begin);\n        Some(v)\n    };"
    )
    s = once(
        s,
        "    fn take(&self) -> Option<Work<'a>> {\n        let mut st = self.state.lock().unwrap();",
        """    fn take(&self, track: &mut meter::Worker) -> Option<Work<'a>> {
        let acquired = meter::stamp();
        let mut st = self.state.lock().unwrap();
        track.locked(acquired);""",
    )
    s = once(
        s,
        "                st.front += 1;",
        "                track.selected = i;\n                st.front += 1;",
    )
    s = once(
        s,
        "            st = self.moved.wait(st).unwrap();",
        """            let waiting = meter::stamp();
            st = self.moved.wait(st).unwrap();
            track.waited(waiting);""",
    )
    s = once(
        s,
        "        while let Some(job) = self.take() {",
        """        let mut track = meter::Worker::start();
        while let Some(job) = self.take(&mut track) {""",
    )
    s = once(
        s,
        """                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                    let mut st = self.state.lock().unwrap();""",
        """                    let t = meter::stamp();
                    let plan = decoder.plan(data, bits[i], levels[i], &mut buf, k)?;
                    track.job(i, t, None);
                    let acquiring = meter::stamp();
                    let mut st = self.state.lock().unwrap();
                    track.locked(acquiring);""",
    )
    s = once(
        s,
        """                    if buf.finish(dst, k)? != stored {
                        return None;
                    }
                    self.state.lock().unwrap().free.push(buf);""",
        """                    let t = meter::stamp();
                    if buf.finish(dst, k)? != stored {
                        return None;
                    }
                    track.job(track.selected, t, Some(dst.len()));
                    let acquiring = meter::stamp();
                    let mut st = self.state.lock().unwrap();
                    track.locked(acquiring);
                    st.free.push(buf);""",
    )
    s = once(
        s,
        "        Some(())\n    }\n}\n\n/// Walk in bit order",
        "        track.close();\n        Some(())\n    }\n}\n\n/// Walk in bit order",
    )
    s = once(
        s,
        "        std::thread::scope(|scope| {\n            let (primary, others)",
        "        meter::enter();\n        std::thread::scope(|scope| {\n            let (primary, others)",
    )
    s = once(
        s,
        "        let st = pool.state.into_inner().ok()?;",
        "        meter::joined();\n        let st = pool.state.into_inner().ok()?;",
    )
    check = "        if st.need == 0 && (st.front != self.bits.len() || !valid(self.data, self.bits, &st.plans))"
    s = once(s, check, "        let t = meter::stamp();\n" + check)
    end = "        Some(st)\n    }\n}\n\nfn place("
    s = once(s, end, "        if st.need == 0 { meter::validated(t); }\n" + end)
    path.write_text(s)
    path = root / "budget.rs"
    s = path.read_text()
    scan = "    let bits = candidates(data, workers)?;"
    s = once(
        s,
        scan,
        "    super::meter::attempt(workers);\n"
        + scan
        + "\n    super::meter::discovered(bits.len());",
    )
    alloc = "    let mut dst = first(shape.capacity.min(limit))?;"
    s = once(
        s,
        alloc,
        "    super::meter::budget(shape.workers);\n" + alloc + "\n    super::meter::allocated();",
    )
    grow = "        grow_toward(&mut dst, at, want, grown.max(want).min(limit), &mut extend)?;"
    s = once(
        s,
        grow,
        "        let t = super::meter::stamp();\n" + grow + "\n        super::meter::grow(t);",
    )
    final = "    drop(carry);\n    dst.truncate(at);\n    dst.shrink_to_fit();"
    s = once(
        s,
        final,
        """    super::meter::drop_begin();
    drop(carry);
    dst.truncate(at);
    super::meter::shrink_begin();
    dst.shrink_to_fit();
    super::meter::shrink_end();""",
    )
    path.write_text(s)

    path = tree / "src" / "open.rs"
    s = path.read_text()
    i = s.index("        stats.table_bytes = 4 * m as usize;\n", s.index("    fn construct_ranks("))
    i = s.index("\n", i) + 1
    j = s.index("        Some((stats, r.mark, bits))", i)
    clock = "crate::placed::contiguous::meter"
    path.write_text(
        s[:i]
        + f"        let wire_begin = {clock}::stamp();\n"
        + s[i:j]
        + f"        {clock}::wired(wire_begin);\n"
        + s[j:]
    )


def child(tree, diagnostic):
    """Identical outer resource reads. Only the diagnostic arms get task clocks."""
    path = tree / "examples" / "ab.rs"
    s = path.read_text()
    s += "\n" + (HERE / "resource.rs").read_text()
    call = """    marks().read = Some(Instant::now());
    let out = call(&data)?;
    marks().api = Some(Instant::now());"""
    reset = "    mibz2::placed::contiguous::meter::reset();\n" if diagnostic else ""
    s = once(
        s,
        call,
        reset + "    let before = observe_before();\n" + call + "\n    observe_after(before);",
    )
    report = "    let held = held + &marks().json();"
    extra = "\n    let held = held + &handoff_receipt();"
    if diagnostic:
        extra += r"""
    let m = *marks();
    let ledger = mibz2::placed::contiguous::meter::report(m.read.unwrap(),m.api.unwrap());
    let held = held + ",\"handoff_ledger\":" + &ledger;"""
        s = once(
            s,
            """Decoder::Whole => whole(path, h, last, |d| {
            mibz2::decode_parallel(d, threads).map_err(|e| e.to_string())
        }),""",
            """Decoder::Whole => whole(path, h, last, |d| {
            if threads == 1 || threads == 8 {
                let (out,refused) = mibz2::placed::contiguous::decode_direct_within(
                    d,threads,usize::MAX,usize::MAX).map_err(|e| e.to_string())?;
                if refused { return Err("diagnostic direct refusal".into()); }
                Ok(out)
            } else {
                mibz2::decode_parallel(d, threads).map_err(|e| e.to_string())
            }
        }),""",
        )
    path.write_text(once(s, report, report + extra))
