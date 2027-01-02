import sys
T=sys.argv[1]; p=T+'/src/runs/ranks.rs'; s=open(p).read()
def one(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a); s=s.replace(a,b)
one('''    /// where `front` puts each chunk, if not one after the other
    #[cfg(feature = "out-scratch-flat")]
    seats: Vec<u32>,
''','')
one('''/// `lend` is asked once the block is to be read. It has the block's literals and how many frames any
/// block of its bound may need, and gives as many and an address
/// no higher than any of theirs, or declines.
''','''/// `lend` is asked once the block is to be read. It has the block's literals and how many frames any
/// block of its bound may need, and gives as many, or declines.
''')
one('''    lend: impl FnOnce(usize, usize) -> Option<(usize, [&'l mut [&'f mut Frame]; 2])>,
''','''    lend: impl FnOnce(usize, usize) -> Option<[&'l mut [&'f mut Frame]; 2]>,
''')
a=s.index('    let (low, [used, spare]) = lend('); b=s.index('/// Whether the open kernel takes a block the front has read')
s=s[:a]+'''    let [used, spare] = lend(literals, room(b) / (2 * open::STRIDE))?;
    let seats = seat(used, spare);
    // SAFETY: the CPU has every feature this enables. Each seat is a frame's own pointer, made from
    // the reference that holds the frame alone. `used` and `spare` are borrowed until this returns,
    // and nothing reaches a frame through them before it does.
    let records = unsafe { front(b, literals, r, &seats) }?;
    accept(b, r, records)
}

/// Where each frame starts, to write all of it
#[cfg(feature = "out-scratch-flat")]
fn seat<'f>(used: &mut [&'f mut Frame], spare: &mut [&'f mut Frame]) -> Vec<*mut u8> {
    const { assert!(std::mem::size_of::<Frame>() == 2 * open::STRIDE) };
    let every = used.iter_mut().chain(spare.iter_mut());
    every.map(|f| f.as_mut_ptr()).collect()
}

'''+s[b:]
a=s.index('    front::<false>(\n'); b=s.index('/// The bitmaps, and the block\'s literals if')
s=s[:a]+'''    let seats: Vec<_> = out
        .chunks_exact_mut(2 * open::STRIDE)
        .map(|c| c.as_mut_ptr())
        .collect();
    front(b, literals, r, &seats)
}

'''+s[b:]
a=s.index('/// - Queues: chunk `id` is'); b=s.index('///   (`CHUNK + 16 <= STRIDE`).',a)
s=s[:a]+'''/// - Queues: chunk `id` is `2 * open::STRIDE` bytes from `seats[id]`, a pointer to write all of
///   them, and they are the caller's alone to write until this returns. No two overlap. Only chunks
///   below `seats.len()` are taken, `open::CHUNK` ranks of each used. A byte's cursor is in its last
///   chunk at most `CHUNK` ranks in, so a 16-rank store there ends within the chunk
'''+s[b:]
one("A byte with no chunk has `cur == end == 0` and","A byte with no chunk has null for its cursor and its end and")
one('''unsafe fn front<const SEATS: bool>(''','''unsafe fn front(''')
one('''    dst: *mut u8,
    in_out: usize,
    seats: &[u32],
''','''    seats: &[*mut u8],
''')
a=s.index("    #[derive(Clone, Copy)]\n    #[repr(C)]\n    struct Slot {"); b=s.index("    let syms = &b.syms.bytes[..];")
print(repr(s[a-300:a]))
s=s[:a]+s[b:]
one("    assert!(!SEATS || seats.len() == in_out);\n","")
one("u32::try_from(in_out).ok()?","u32::try_from(seats.len()).ok()?")
a=s.index("    // where a rank goes (a byte pointer"); b=s.index("    let iota16 =")
s=s[:a]+s[b:]
one('''    let mut slots = [Slot { cur: 0, end: 0 }; 256];
    // a byte's retained rows so far are `done[a] + slots[a].cur`
    let mut done = [0u32; 256];
''','''    // where a byte's next rank goes, and where its chunk ends (byte pointers: a chunk is not known to
    // be aligned for `u16`). Two arrays, so that each is indexed by the byte alone.
    let mut cur = [std::ptr::null_mut::<u8>(); 256];
    let mut end = [std::ptr::null_mut::<u8>(); 256];
    // twice a byte's rows so far, less its cursor's address, in 32 bits
    let mut done = [0u32; 256];
    macro_rules! rows {
        ($a:expr) => {
            done[$a].wrapping_add(cur[$a] as usize as u32) / 2
        };
    }
''')
one("let (a, w): (usize, u32) = ($a, $w);\n            let s = slots","let (a, w): (usize, usize) = ($a, $w);\n            let s = slots")
one('''            let s = slots.as_mut_ptr().add(a);
            let cur = (*s).cur;
''','''            let (cur, end) = (cur.as_mut_ptr().add(a), end.as_mut_ptr().add(a));
            let (at, to) = (*cur, (*cur).wrapping_add(2 * w));
''')
one('''            if cur + w <= (*s).end {
                _mm256_storeu_si256(to!(cur), ranks);
                (*s).cur = cur + w;
''','''            if to <= *end {
                _mm256_storeu_si256(at.cast(), ranks);
                *cur = to;
''')
one('''                let k = (*s).end - cur;
''','''                let k = (*end as usize - at as usize) / 2;
''')
one('''                    _mm256_storeu_si256(to!(cur), ranks);
''','''                    _mm256_storeu_si256(at.cast(), ranks);
''')
a=s.index("                let base = if SEATS {"); b=s.index("            let (l, crossed) = low.overflowing_add",a)
s=s[:a]+'''                let base = *seats.add(id as usize);
                done[a] = done[a]
                    .wrapping_add(*end as usize as u32)
                    .wrapping_sub(base as usize as u32);
                let rest = _mm256_add_epi16(ranks, _mm256_set1_epi16(k as i16));
                _mm256_storeu_si256(base.cast(), rest);
                *cur = base.add(2 * (w - k));
                *end = base.add(2 * CHUNK as usize);
            }
'''+s[b:]
one("done[j].wrapping_add(slots[j].cur)","rows!(j)"); one("done[a].wrapping_add(slots[a].cur)","rows!(a)",2)
one("queue!(a, total as u32);","queue!(a, total as usize);"); one("queue!(a, 1u32);","queue!(a, 1);")
# tests
i=s.index('    fn in_frames('); j=s.index("            let low = bytes.as_ptr() as usize;\n",i); s=s[:j]+s[j:].replace("            let low = bytes.as_ptr() as usize;\n","",1)
one('''            let mut seats = Vec::new();
''','')
one('''                seat(&mut seats, low, &mut all, &mut spare).expect("one slab");
                front::<true>(b, literals, &mut f, low as *mut u8, seats.len(), &seats)
''','''                let seats = seat(&mut all, &mut spare);
                front(b, literals, &mut f, &seats)
''')
a=s.index("            // from an odd address, or one above a frame's\n"); b=s.index("            if lent < need {",a); s=s[:a]+s[b:]
one('''            let low = frames.low;
            let n = try_front_in''','''            let n = try_front_in''')
one("Some((low, [&mut used[..], &mut spare[..]]))","Some([&mut used[..], &mut spare[..]])")
a=s.index("        // hostile lends through the safe function"); b=s.index("        // none lent, then too few",a); s=s[:a]+s[b:]
i=s.index("        // none lent, then too few"); print(s[i:i+900])
open(p,'w').write(s)
p=T+'/src/placed/contiguous.rs'; s=open(p).read()
one(") -> Option<(usize, [&'l mut [&'f mut Frame]; 2])> {",") -> Option<[&'l mut [&'f mut Frame]; 2]> {")
one('''            .then(|| {
                let both = [&mut lent.used[..], &mut lent.spare[..]];
                (self.frames.low, both)
            })
''','''            .then(|| [&mut lent.used[..], &mut lent.spare[..]])
''')
open(p,'w').write(s)
p=T+'/src/placed/contiguous/frames.rs'; s=open(p).read()
one('''            low: bytes.as_ptr() as usize,
''',''); one('''    /// the address of the lowest
    pub(crate) low: usize,
''','')
open(p,'w').write(s)
