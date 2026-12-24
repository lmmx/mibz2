import re, sys

p = sys.argv[1]
s = open(p).read()
a, b = s.split("    /// Build the table for `lens`: `K=2` pairs", 1)


def rep(o, n, c=1):
    global b
    assert b.count(o) >= 1, o
    b = b.replace(o, n) if c == 0 else b.replace(o, n, c)


a = a.replace(
    "const LUT_LEN: usize = 1 << LUT_BITS;",
    "const LUT_LEN: usize = 1 << LUT_BITS;\npub const WIDE_BITS: u32 = 11;\nconst WIDE_LEN: usize = 1 << WIDE_BITS;\npub static TH: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(31);",
)
a = a.replace(
    "pub(crate) lut: [u32; LUT_LEN]", "pub(crate) lut: [u32; WIDE_LEN],\n    bits: u32"
).replace("lut: [0; LUT_LEN],", "lut: [0; WIDE_LEN],\n            bits: LUT_BITS,")
# drop the reference builder
i = a.find("    /// The builder `build_into` replaced")
a = a[:i]
rep(
    "        self.multi = build_pairs && 2 * min_l <= LUT_BITS as usize;",
    """        // Kraft mass of the codes past the 10-bit root, in root entries
        let covered = if min_l > 10 { 0 } else { ((limit[max_l.min(10)] + 1) as i64) << (10 - max_l.min(10)) };
        let tail = (LUT_LEN as i64 - covered) as i32;
        self.bits = if build_triples && tail >= TH.load(std::sync::atomic::Ordering::Relaxed) { WIDE_BITS } else { LUT_BITS };
        self.multi = build_pairs && 2 * min_l <= LUT_BITS as usize;""",
)
i = b.find("    fn fill_triples")
j = b.find("    /// Every field equal, bit for bit")
f = b[i:j]
f = f.replace("[(0i64, -1i64); 11]", "[(0i64, -1i64); WIDE_BITS as usize + 1]").replace(
    "[0usize; 11]", "[0usize; WIDE_BITS as usize + 1]"
)
f = (
    f.replace("LUT_BITS", "self.bits")
    .replace("WIDE_self.bits", "WIDE_BITS")
    .replace("LUT_LEN", "(1usize << self.bits)")
    .replace("self.lut[filled_to..]", "self.lut[filled_to..1 << self.bits]")
    .replace("&mut [u32; (1usize << self.bits)]", "&mut [u32; WIDE_LEN]")
)
b = b[:i] + f + b[j:]
i = b.find("    #[allow(clippy::too_many_arguments)]")
b = (
    b[:i]
    + """    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub(crate) fn decode_run<S: SymSink>(&self, r_out: &mut Reg, data: &[u8], chunk: &mut [u8; CHUNK_LEN], patches: &mut Patches, ck_out: &mut usize, syms: &mut S, target: usize) -> Result<bool, ErrorKind> {
        if self.bits == WIDE_BITS {
            self.decode_run_w::<WIDE_BITS, S>(r_out, data, chunk, patches, ck_out, syms, target)
        } else {
            self.decode_run_w::<LUT_BITS, S>(r_out, data, chunk, patches, ck_out, syms, target)
        }
    }

"""
    + b[i:].replace("fn decode_run<S: SymSink>", "fn decode_run_w<const W: u32, S: SymSink>", 1)
)
i = b.find("fn decode_run_w<")
j = b.find("    #[cold]\n    #[inline(never)]\n    fn decode_entry_slow")
b = (
    b[:i]
    + b[i:j].replace("LUT_BITS", "W").replace("r.buf >> (54 - d_w)", "r.buf >> (64 - W - d_w)")
    + b[j:].replace("r.buf >> (54 - d_w)", "r.buf >> (64 - self.bits - d_w)")
)
open(p, "w").write(a + "    /// Build the table for `lens`: `K=2` pairs" + b)
