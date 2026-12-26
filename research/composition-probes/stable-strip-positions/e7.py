"""E7. Keep stock as a complete fallback. Generate the seal from its actual source."""
from pathlib import Path

HERE = Path(__file__).resolve().parent
OSF = "src/open/endpoint/out_scratch_flat.rs"


def replace(text, old, new):
    if text.count(old) != 1:
        raise ValueError(old)
    return text.replace(old, new)


def seal(text):
    start = text.index("        begin_inline_reset(if n >= 65_536",
                       text.index("    fn induced_out_scratch_flat_with"))
    last = "        Some(cursors)\n    }"
    end = text.index(last, start) + len(last)
    source = text[start:end]
    for old, new in (
        ("L::next(live, 0, 0)", "built.first"),
        ("live[id as usize * L::STRIDE + L::STRIDE - 2]", "live[id as usize][1] >> 16"),
        ("live[id as usize * L::STRIDE + L::STRIDE - 1]", "live[id as usize][3]"),
        ("live[id as usize * L::STRIDE + L::BOTTOM] + in_node",
         "live[id as usize][2] - node_width + in_node"),
        ("L::next(live, id, 0)", "live[id as usize][0] & 65535"),
    ):
        source = replace(source, old, new)
    assert "L::" not in source and "unsafe" not in source
    return source + "\n}\n"


def apply(src, change, mode):
    path = "src/open.rs"
    change(src, path, "        self.edges[..3 * ns].copy_from_slice(&r.strips);\n", "")
    call = """        let cursors = self.induced_rank_edges(
            ns,
            n as u32,
            m,
            &r.thin.0,
            &r.thick.0,
            &mut stats,
            &mut out[tape..],
        )?;"""
    new = """        let cursors = if let Some(order) = self.induced_arrivals(
            &r.strips, n as u32, m, &r.thin.0, &r.thick.0, &mut stats, &mut out[tape..],
        ) {
            // ARRIVED
            order
        } else {
            self.edges[..3 * ns].copy_from_slice(&r.strips);
            self.induced_rank_edges(
                ns, n as u32, m, &r.thin.0, &r.thick.0, &mut stats, &mut out[tape..],
            )?
        };"""
    if mode == "census":
        new = replace(new, "// ARRIVED", 'eprintln!("E7 {ns} {n} {m}");')
    change(src, path, call, new)
    change(src, OSF[:-3]+"/retained.rs", "    fn before(&mut self,",
           "    pub(super) fn before(&mut self,")
    entry = (HERE/"e7_entry.rs").read_text()
    slots = (HERE/"e7_slots.rs").read_text()
    if mode == "sim":
        entry = replace(entry, "    pub(in crate::open) fn induced_arrivals(", "    #[inline(never)]\n    pub(in crate::open) fn induced_arrivals(")
        slots = replace(slots, "#[inline(always)]\npub(super) fn build_arrivals(",
                        "#[inline(never)]\npub(super) fn build_arrivals(")
    target = src / OSF
    text = target.read_text()
    target.write_text(text + entry + seal(text))
    (src/(OSF[:-3]+"/slots.rs")).write_text(slots)


def cover(src, change, append):
    """Count structural witnesses only in the property export."""
    file = OSF[:-3]+"/slots.rs"
    with (src/file).open("a") as f:
        f.write("""
std::thread_local! {
    pub(super) static EVENTS: std::cell::Cell<[usize; 9]> = const { std::cell::Cell::new([0;9]) };
}
""")
    old = "        if other_b == j {"
    change(src, file, old, """        EVENTS.with(|t| {
            let mut events = t.get();
            for (k,yes) in [
                other_b == j,
                aw < bw,
                aw > bw,
                aw == bw && other_b != j,
                y[2] != 0 && aw < bw,
                (1..=900000).contains(&x[2]) && aw > bw,
                other_a == px && aw <= bw && px!=0,
                other_b == py && aw >= bw && py!=0,
                (1..=900000).contains(&x[2]) && y[2]!=0,
            ].into_iter().enumerate() { events[k] += usize::from(yes); }
            t.set(events);
        });
""" + old)
    append(src,OSF,"e7_tests.rs")
