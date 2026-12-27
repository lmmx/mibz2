"""dense.rs with the block's lane beside it: `front` asks for symbols as it goes and `appends` runs the fused turns while the lane lives"""
X = "/home/user/mibz2/research/explorations/compressed-front-end/kern/src/dense.rs"
s = open(X).read()
def sub(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)
sub("use crate::Front;\n", "use crate::fused::Feed;\n")
sub("impl Front for Dense {\n    fn front(&mut self, s: &Syms) -> bool {", "impl Dense {\n    pub fn whole(&mut self, s: &Syms, feed: &mut Feed) -> bool {")
sub("unsafe { self.attempt(s) }.is_some()", "unsafe { self.attempt(s, feed) }.is_some()")
sub("    fn canon(&self) -> Canon {", "    pub fn canon(&self) -> Canon {")
sub("unsafe fn attempt(&mut self, s: &Syms) -> Option<()> {\n        let b = &Block {", "unsafe fn attempt(&mut self, s: &Syms, feed: &mut Feed) -> Option<()> {\n        let mut b = Block {")
sub("""        if self.out.len() < need {
            if b.declined""", """        if self.out.len() < need {
            feed.upto(usize::MAX);
            b.syms = feed.all();
            if b.declined""")
sub("        let mut found = None;\n        if !self.st.failed {\n            found = self.front(b);\n        }", "        let mut found = None;\n        if !self.st.failed {\n            found = self.front(&b, feed);\n        }\n        // (whatever became of the front, the symbols are read to their end)\n        feed.upto(usize::MAX);\n        b.syms = feed.all();\n        let b = &b;")
sub("unsafe fn front(&mut self, b: &Block) -> Option<usize> {\n        let (syms, max_len, p) = (b.syms, b.max_len, b.p);", "unsafe fn front(&mut self, b: &Block, feed: &mut Feed) -> Option<usize> {\n        let (syms, max_len, p) = (b.syms, b.max_len, b.p);\n        let mut len = feed.upto(feed.first);")
sub("        let open = syms.iter().take(DIGITS + 2)", "        let open = syms[..len].iter().take(DIGITS + 2)")
sub("        let mut at = if open == syms.len() { open } else { 0 };", "        let mut at = if open == len { open } else { 0 };")
sub("        while at < syms.len() {\n            let left = syms.len() - at;", "        while at < len {\n            part(6);\n            len = feed.upto(at + BATCH + OVER);\n            feed.want = at + 2 * BATCH + OVER;\n            part(2);\n            let left = len - at;")
sub("if at == 4 * BATCH && literals * syms.len() * 10 > most * at * 9 && b.too_many_literals(count(syms)) {", "if at == 4 * BATCH && literals * syms.len() * 10 > most * at * (if feed.lane.end.is_some() { 9 } else { 12 }) && b.too_many_literals({\n                len = feed.upto(usize::MAX);\n                count(&syms[..len])\n            }) {")
sub("appends(st, q, &mut self.cuts, m, dense, alphabet);", "appends(st, q, &mut self.cuts, m, dense, alphabet, feed);", 2)
sub("m: u32, n: usize, alphabet: &[u8]) {\n    let few", "m: u32, n: usize, alphabet: &[u8], feed: &mut Feed) {\n    let few")
sub("let run = move |from, n| if few { append::<32>(st, q, from, n) } else { append::<64>(st, q, from, n) };", "let mut run = move |from, n| if few { both::<32>(st, q, from, n, feed) } else { both::<64>(st, q, from, n, feed) };")
sub("struct State {", "pub struct State {")
# a turn's widths right before the slots, so that both have short addresses from one register
w = """    /// a turn's widths, each in both halves of a word, in the order that an unpacking inside 16 bytes leaves
    wide: [u32; TURN],
"""
sub(w, "")
sub("    /// each slot's cursor: the place its next rank", w + "    /// each slot's cursor: the place its next rank")
sub("/// 64 slots from here on, the second 32", """/// The literals `from..n`, with lookups beside them while the block's lane has some
///
/// # Safety
/// As `append`
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn both<const SLOTS: usize>(st: *mut State, q: *mut u8, from: usize, n: usize, feed: &mut Feed) {
    let pairs = addr_of!((*st).pairs).cast::<u16>().add(PRE);
    let log = addr_of_mut!((*st).log).cast::<u32>().add(PRE);
    let mut at = from;
    while at < n {
        let Some(turn) = feed.turn(n - at, SLOTS == 64) else {
            part(13);
            append::<SLOTS>(st, q, at, n);
            break;
        };
        let e = feed.run(turn, [
            pairs.add(at) as u64,
            log.add(at) as u64,
            pairs.add(n) as u64,
            0,
            addr_of_mut!((*st).slots) as u64,
            q.wrapping_sub(2 * LEAD as usize) as u64,
        ]);
        at = (e - pairs as u64) as usize / 2;
    }
    crate::fused::note(|| {
        let l = std::slice::from_raw_parts(log.add(from), n - from);
        crate::fused::hash(l.iter().map(|&x| x.into()).chain((&(*st).slots)[..SLOTS].iter().map(|&x| x.into())).chain((&(*st).p)[..SLOTS].iter().map(|&x| x.into())))
    });
}

pub const OFF_P: isize = offset_of!(State, p) as isize - offset_of!(State, slots) as isize;
pub const OFF_V: isize = offset_of!(State, v) as isize - offset_of!(State, slots) as isize;
pub const OFF_TAIL: isize = offset_of!(State, tail) as isize - offset_of!(State, slots) as isize;
pub const OFF_NAME: isize = offset_of!(State, name) as isize - offset_of!(State, slots) as isize;
pub const OFF_BY: isize = offset_of!(State, by) as isize - offset_of!(State, slots) as isize;
pub const OFF_DEEP: isize = offset_of!(State, deep) as isize - offset_of!(State, slots) as isize;
const _: () = assert!(offset_of!(State, wide) + 64 == offset_of!(State, slots));

#[repr(C)]
pub struct Two(u64, u64);

/// What a fused turn does not do itself: a literal whose chunk is full (`k` its slot), or of a rank past 95 (32). `p` and `v` are in `State`. The new cursor
/// and the slot
///
/// # Safety
/// From `cfe_deep` only
#[unsafe(no_mangle)]
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe extern "sysv64" fn cfe_cold(slots: *mut u32, q: *mut u8, k: u64, pair: *const u16) -> Two {
    let st = slots.byte_sub(offset_of!(State, slots)).cast::<State>();
    let q = q.wrapping_add(2 * LEAD as usize);
    let (w, r) = (u32::from(*pair & 0xFF), usize::from(*pair >> 8));
    let v = _mm256_load_si256(addr_of!((*st).v).cast());
    let mut slot = k as usize;
    if slot >= 32 {
        let at = addr_of_mut!((*st).p).cast::<__m256i>();
        let p = _mm256_load_si256(at);
        let less = _mm256_cmpgt_epi8(_mm256_setzero_si256(), _mm256_set1_epi8(r as i8));
        let p = _mm256_sub_epi8(p, less);
        let e = _mm256_cmpeq_epi8(p, _mm256_set1_epi8(32));
        _mm256_store_si256(at, _mm256_andnot_si256(e, p));
        slot = (_mm256_movemask_epi8(e) as u32).trailing_zeros() as usize;
        enter::<32>(st, slot, r);
        let c = *slots.add(slot);
        _mm256_storeu_si256(q.add(2 * (c - LEAD) as usize).cast(), v);
        if (c & (STRIDE - 1)) + w < STRIDE {
            return Two(u64::from(c + w), slot as u64);
        }
    }
    Two(grow(st, q, slot, w, &v).into(), slot as u64)
}

/// The same with 64 slots
///
/// # Safety
/// From `cfe_deep64` only
#[unsafe(no_mangle)]
#[target_feature(enable = "avx,avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe extern "sysv64" fn cfe_cold64(slots: *mut u32, q: *mut u8, k: u64, pair: *const u16) -> Two {
    let st = slots.byte_sub(offset_of!(State, slots)).cast::<State>();
    let q = q.wrapping_add(2 * LEAD as usize);
    let (w, r) = (u32::from(*pair & 0xFF), usize::from(*pair >> 8));
    let v = _mm256_load_si256(addr_of!((*st).v).cast());
    let mut slot = k as usize;
    if slot >= 64 {
        let at = addr_of_mut!((*st).p).cast::<__m256i>();
        let less = _mm256_cmpgt_epi8(_mm256_setzero_si256(), _mm256_set1_epi8(r as i8));
        let mut found = 0u64;
        for j in 0..2 {
            let p = _mm256_sub_epi8(_mm256_load_si256(at.add(j)), less);
            let e = _mm256_cmpeq_epi8(p, _mm256_set1_epi8(64));
            _mm256_store_si256(at.add(j), _mm256_andnot_si256(e, p));
            found |= u64::from(_mm256_movemask_epi8(e) as u32) << (32 * j);
        }
        slot = found.trailing_zeros() as usize;
        enter::<64>(st, slot, r);
        let c = *slots.add(slot);
        _mm256_storeu_si256(q.add(2 * (c - LEAD) as usize).cast(), v);
        if (c & (STRIDE - 1)) + w < STRIDE {
            return Two(u64::from(c + w), slot as u64);
        }
    }
    Two(grow(st, q, slot, w, &v).into(), slot as u64)
}

/// 64 slots from here on, the second 32""")
open("src/dense.rs", "w").write(s)

s = open("/home/user/mibz2/research/explorations/compressed-front-end/lanes/src/lanes.rs").read()
sub("struct Regs {", "pub struct Regs {")
sub("    r: Regs,\n    pub d", "    pub r: Regs,\n    pub d")
sub("    fn written(&self)", "    pub fn written(&self)")
sub("    fn meet(&mut self", "    pub fn meet(&mut self")
sub("    fn go(&mut self", "    pub fn go(&mut self")
sub("    fn at(&self)", "    pub fn at(&self)")
a = s.index("// (`targets.sh` assembles"); b = s.index("/// Beside the lane's number")
s = s[:a] + "use crate::fused::cfe_lane_one;\n" + s[b:]
sub("                2 => cfe_lane_two(p),\n                3 => cfe_lane_three(p),\n", "")
open("src/lanes.rs", "w").write(s)
s = open("/home/user/mibz2/research/explorations/compressed-front-end/tables/with-lanes/src/lib.rs").read()
sub("use cfe_lanes::tree", "use crate::tree")
s = s.replace("//! ", "// ")
open("src/quick.rs", "w").write(s)
