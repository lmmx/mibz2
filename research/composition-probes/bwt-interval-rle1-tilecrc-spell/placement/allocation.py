"""Untimed capacity ledger at the join before dropping state or shrinking output.

Every number is a count of live bytes requested by the named owned
arrays. This excludes allocator overhead, thread stacks and temporaries
already dropped, so use the paid RSS and faults for the process footprint.
"""


def apply(src, arm, change, suffix):
    variant = arm in ("E", "Q", "T")
    suffix(src / "lib.rs", """
#[cfg(placement_audit)]
fn owned<T>(v: &Vec<T>) -> usize {
    std::mem::size_of::<T>() * v.capacity()
}
""")

    def measure(path, name, vectors, extra=""):
        terms = ["crate::owned(&self." + member + ")" for member in vectors.split()]
        if extra:
            terms.append(extra)
        suffix(src / path, """
#[cfg(placement_audit)]
impl """ + name + """ {
    pub(crate) fn placement_bytes(&self) -> usize {
        """ + " + ".join(terms) + """
    }
}
""")

    measure("block.rs", "ScanScratch", "", " + ".join(
        "std::mem::size_of_val(&*self." + field + ")" for field in ("runs", "tables", "chunk", "patches")))
    measure("runs.rs", "Runs", "runs lit one")
    measure("bwt.rs", "Segmented", "tt.0 seg.bufs seg.starts seg.next seg.bitmap",
            "self.seg.bufs.iter().map(Vec::capacity).sum::<usize>()")
    measure("open/endpoint.rs", "Endpoint", "stack")
    measure("open/lanes.rs", "Arena", "slabs chunk_seg tails order visited", "self.slabs.len() * SLAB")
    measure("open/outq.rs", "Spill", "next ovf cuts")
    measure("open/out_tail_tour.rs", "Arena", "next_page")
    measure("open.rs", "Kernel", "tiles directory bands offsets edges extra",
            "self.endpoint.placement_bytes() + self.spill.placement_bytes()"
            " + self.lanes.placement_bytes() + self.tour.placement_bytes()")
    if variant:
        measure("open/interval_rle.rs", "RleMeta", "aa_bands suffix_bands interior_bands hits revert edit_buf")
    meta = "k.rle_meta.placement_bytes()" if variant else "0"
    suffix(src / "open.rs", """
#[cfg(placement_audit)]
impl OpenCellsOf<false> {
    pub(crate) fn ledger(&self) -> [usize; 4] {
        let k = &self.open;
        [
            self.fallback.placement_bytes(),
            k.placement_bytes(),
            crate::owned(&k.spelling) + crate::owned(&k.inline16) + crate::owned(&k.lens),
            """ + meta + """,
        ]
    }
}
""")
    program = """
        state.free.iter().filter_map(|b| b.program.as_ref())
            .map(|p| p.spare() + std::mem::size_of::<crate::open::Program>()).sum::<usize>()
""" if variant else "0"
    anchor = "    drop(state);"
    change(src / "placed/contiguous/budget.rs", anchor, """
    #[cfg(placement_audit)]
    {
        use crate::owned;
        assert!(state.pending.iter().all(Option::is_none));
        let buffers = state.free.len();
        let pre = state.free.iter().map(|b| owned(&b.pre)).sum::<usize>();
        let runs = state.free.iter().map(|b| owned(&b.runs)).sum::<usize>();
        let program = """ + program + """;
        let mut scratch = 0;
        let mut fields = [0; 4];
        for d in &decode.decoders {
            let s = &d.scratch;
            scratch += owned(&s.ll) + owned(&s.checkpoints) + owned(&s.rle) + owned(&s.rle_runs)
                + s.runs.placement_bytes() + d.syms.byte_capacity() + d.scan.placement_bytes();
            for (v, delta) in fields.iter_mut().zip(s.inverse.ledger()) {
                *v += delta;
            }
        }
        let lists = owned(&bits) + owned(&decode.levels) + owned(&decode.decoders)
            + owned(&state.free) + owned(&state.pending) + owned(&state.plans);
        let [fallback, open, dict, metadata] = fields;
        let bytes = shape.capacity + lists + scratch + fallback + open + dict + metadata
            + pre + runs + program;
        eprintln!("ledger {buffers} {lists} {scratch} {fallback} {open} {dict} {metadata} {pre} {runs} {program} {bytes}");
    }
""" + anchor)
