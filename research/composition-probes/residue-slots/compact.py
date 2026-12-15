"""Narrow the residue event without putting the 16-row decision on the producer."""


def narrow(h, old):
    def replace(file, a, b):
        old.altered(h / file, a, b)

    replace(
        "emit.rs",
        "dest[used].write((total << 32) | here as u64);",
        """let w=total as u32;
            // Low byte is the letter in both formats. A very long
            // width reuses the ordinal, never needed by a thick strip.
            let event = if w < 240 { here | (w << 24) } else { 0xf0000000 | (w<<8) | a as u32 };
            dest[used].write(event);""",
    )
    replace("order.rs", "pub events: Vec<u64>", "pub events: Vec<u32>")
    replace("order.rs", "r >> 32 > 16", "r >> 24 > 16")
    replace("order.rs", "(r >> 32) as usize", "crate::runs::width(r) as usize")
    replace(
        "order.rs",
        "if 2 * retained + 34 * 256 > n",
        "if self.sums.iter().any(|&v| v>>24!=0) || 2 * retained + 34 * 256 > n",
    )
    old.append(
        h / "order.rs",
        """
#[inline(always)]
pub(crate) fn width(r:u32)->u32 {
    if r>=0xf0000000 { (r>>8)&0xfffff } else { r>>24 }
}""",
    )
    s = (h / "consume.rs").read_text()
    s = s.replace("let w = (r >> 32) as u32;", "let w = crate::runs::width(r);", 1)
    s = s.replace("let mut ends = [0u64; 256];", "let mut ends = starts;")
    s = s.replace("batch: &[u64]", "batch: &[u32]").replace(
        "ends: &mut [u64; 256]", "ends: &mut [u32; 256]"
    )
    a = s.index("        let w = (r >> 32) as u32;")
    b = s.index("            let j = cur", a)
    s = (
        s[:a]
        + """        let w = r >> 24;
        if w <= 16 {
            let q = r >> 8 & 65535;
            let cur = base[a].wrapping_add(2 * q);
            ends[a] = cur + 2*w;
"""
        + s[b:]
    )
    s = old.replace(
        s,
        "            let pos = m + deleted;",
        """            let w = crate::runs::width(r);
            let cur=ends[a];
            let pos = m + deleted;""",
    )
    s = old.replace(
        s, "                m += 1;", "                ends[a] += 2;\n                m += 1;"
    )
    s = (
        s[: s.index("fn snapshot(")]
        + """fn snapshot(last:&[u32;256], _base:&[u32;256], starts:&[u32;256])->[u32;256] {
    std::array::from_fn(|i| (last[i]-starts[i])/2)
}
"""
    )
    (h / "consume.rs").write_text(s)
