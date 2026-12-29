"""Assemble a named research arm in a fresh directory. G is unmodified V6."""
import argparse
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent / "compressed-front-end/guarded"))
import build as guarded

def change(path, before, after):
    text = path.read_text()
    assert text.count(before) == 1, (path, before)
    path.write_text(text.replace(before, after))

def cap(src):
    change(src / "joined/dense.rs",
           "3 * (max_len / (LIMIT as usize + 1) + 4 + BATCH / 4) + 2",
           """// At entry to the first batch at most two pieces of the initial
        // run exist. Each later batch inherits at most NARROW_STRIPS + 4
        // records (see 'many'). Each symbol can begin at most one strip.
        // A split at the primary row can add one more. Replays rewind,
        // never append twice. Allow four spare records and the final
        // wide store even for malformed data. Keep the tighter original
        // row bound where it wins.
        let by_rows = max_len / (LIMIT as usize + 1) + 4 + BATCH / 4;
        let by_batches = NARROW_STRIPS + 4 + BATCH + 4;
        3 * by_rows.min(by_batches) + 2""")

def borrow(src):
    """Pass the rank front's immutable strips through to the reader."""
    p = src / "open.rs"
    change(p, "let need = (5 * ns + 4 * Self::nodes_most(ns)).max(m as usize);",
           """// The header needs only the image. Preserve the original
        // availability of the 1,024-word LONG table even on small blocks.
        let header = (2 * ns).max((5 * ns).min(1024));
        let need = (header + 4 * Self::nodes_most(ns)).max(m as usize);""")
    change(p, "        self.edges[..3 * ns].copy_from_slice(&r.strips);\n", "")
    change(p, "let cursors = self.induced_rank_edges(\n            ns,",
           "let cursors = self.induced_rank_edges(\n            Some(&r.strips),\n            ns,")
    change(p, "            self.induced_rank_edges(\n                ns,",
           "            self.induced_rank_edges(\n                None,\n                ns,")
    p = src / "open/endpoint/out_scratch_flat.rs"
    change(p, "Direct retained-rank `Narrow` construction on `edges[0..3*ns]`",
           "Direct retained-rank `Narrow` construction on borrowed strips or `edges[0..3*ns]`")
    change(p, "Returns `None` without modifying `edges[0..3*ns]`",
           "Returns `None` without modifying the source strips")
    change(p, "fn induced_rank_edges(\n        &mut self,",
           "fn induced_rank_edges(\n        &mut self,\n        strips: Option<&[u32]>,")
    change(p, "Some((m, thick)),", "Some((m, thick, strips)),")
    change(p, "rank: Option<(u32, &[u32; 256])>", "rank: Option<(u32, &[u32; 256], Option<&[u32]>)>")
    prefix = "let nodes_words = L::STRIDE * most;\n        #[cfg(feature = \"retained-ranks\")]\n        "
    change(p, prefix + "let hdr_words = if rank.is_some() { 5 * ns } else { 4 * ns };",
           prefix + """let hdr_words = match rank {
            Some((_, _, Some(_))) => (2 * ns).max((5 * ns).min(1024)),
            Some(_) => 5 * ns,
            None => 4 * ns,
        };""")
    change(p, "let direct = rank.map(|(m, thick)| {", "let direct = rank.map(|(m, thick, strips)| {")
    change(p, "let (strips_raw, image) = hdr.split_at_mut(3 * ns);",
           """let (strips_raw, image): (&[u32], &mut [u32]) = match strips {
                Some(s) => (s, hdr),
                None => {
                    let (s, image) = hdr.split_at_mut(3 * ns);
                    (&*s, image)
                }
            };""")
    change(src / "open/endpoint/out_scratch_flat/retained.rs",
           "directly into `image` (`edges[3*ns..5*ns]`)", "directly into `image` (two words per strip)")

def skip(src):
    """Skip speculative writes for empty second-level groups."""
    p = src / "joined/fast.rs"
    change(p, "            // SAFETY of the pointers: `w`", """            // This length has not closed a root, or the cell budget
            // truncated it to zero roots. Carry the canonical boundary
            // forward. Leave i at the first outstanding shorter code.
            if r == w {
                from = to;
                continue;
            }
            // SAFETY of the pointers: `w`""")
    change(p, """            // shorter codes under the first of these entries: mostly none to two
            let stop = if r == w { i } else { at[l] as usize };
            for _ in 0..2 {
                let k = *keys.add(i);
                let go = usize::from(i < stop);
                let n = go << ((l as u32).wrapping_sub(u32::from(k)) & 31);
                fill(sub.add(o), k, n);
                (i, o) = (i + go, o + n);
            }""", """            // Only shorter codes still awaiting a completed root.
            let stop = at[l] as usize;""")
    change(p, """            let n = if r == w {
                0
            } else {
                ((r as u32) << 10).min(to) - from >> (20 - l)
            } as usize;""", """            let n = ((((r as u32) << 10).min(to) - from) >> (20 - l)) as usize;""")

def position(src):
    import hashlib
    patch = HERE.parent / "compressed-front-end/join/patches/other-branch/b2v9.patch"
    assert hashlib.sha256(patch.read_bytes()).hexdigest() == "95076854acc4473b16db6cc428d4aa20772b71e1a86833bba5dff0549063f83b"
    guarded.v5.join.apply(patch, src.parent)

def tails(src):
    """Drain eight identical trailing lengths at once, retaining >=3 scalar symbols."""
    p = src / "joined/fast.rs"
    change(p, "    let keys = z.keys.as_mut_ptr();", """    // Bzip2 tables often end in a long run of equally rare symbols.
    // They occupy the end of their length's bucket in symbol order.
    // Leave its lower part and all other buckets to the two-ended loop.
    let mut remaining = alpha;
    let mut upper = [0u32; 24];
    upper.copy_from_slice(&at[1..25]);
    while remaining >= 11 {
        let f = remaining - 8;
        let l = z.lens[f];
        if z.lens[f..remaining] != [l; 8] {
            break;
        }
        let end = upper[l as usize] as usize;
        let start = end - 8;
        let initial = L::cell(0, 0) as u32 + f as u32 * L::STEP + l as u32;
        for (j, slot) in z.keys[start..end].iter_mut().enumerate() {
            *slot = (initial + j as u32 * L::STEP) as u16;
        }
        upper[l as usize] = start as u32;
        remaining = f;
    }
    let keys = z.keys.as_mut_ptr();""")
    change(p, "let (mut lo, mut hi) = ([0u32; 24], [0u32; 24]);", "let (mut lo, mut hi) = ([0u32; 24], upper);")
    change(p, "        std::ptr::copy_nonoverlapping(at.as_ptr().add(1), hi.as_mut_ptr(), 24);\n", "")
    change(p, "let (mut f, mut g) = (len, len.add(alpha - 1));", "let (mut f, mut g) = (len, len.add(remaining - 1));")
    change(p, "first + (alpha as u32 - 1) * L::STEP", "first + (remaining as u32 - 1) * L::STEP")

def fold(src):
    """Charge each uniform suffix octet once, both to counts and to scattering."""
    p = src / "joined/fast.rs"
    change(p, "    let (mut a, mut b) = (zero, zero);\n    let mut i = 0;\n    while i < alpha {",
           """    // Peel only a suffix of the final length. Each octet
    // contributes four to each histogram. Even the largest alphabet
    // contributes at most 129 per counter. Keep >= 3 scalar symbols.
    let tail = z.lens[alpha - 1] as usize;
    let mut prefix = alpha;
    while prefix >= 11 && z.lens[prefix - 8..prefix] == [tail as u8; 8] {
        prefix -= 8;
    }
    let mut seed = [0u8; 32];
    seed[31 - tail] = ((alpha - prefix) / 2) as u8;
    let hist = _mm256_loadu_si256(seed.as_ptr().cast());
    let (mut a, mut b) = (hist, hist);
    let mut i = 0;
    while i + 1 < prefix {""")
    change(p, "        // (in an odd alphabet the last read is a 0 past it)\n", "")
    change(p, "    let mut counts = [zero; 2];", """    if i < prefix {
        a = _mm256_add_epi8(
            a,
            _mm256_loadu_si256(HOT.0.as_ptr().add(*len.add(i) as usize).cast()),
        );
    }
    let mut counts = [zero; 2];""")
    change(p, "    let keys = z.keys.as_mut_ptr();", """    // All lengths are validated. A uniform suffix is last in its
    // bucket, in increasing symbol order. Prefix and suffix are disjoint.
    let stop = at[tail + 1] as usize;
    let base = stop - (alpha - prefix);
    for j in (prefix..alpha).step_by(8) {
        let start = base + (j - prefix);
        let initial = L::cell(0, 0) as u32 + j as u32 * L::STEP + tail as u32;
        for (k, slot) in z.keys[start..start + 8].iter_mut().enumerate() {
            *slot = (initial + k as u32 * L::STEP) as u16;
        }
    }
    let keys = z.keys.as_mut_ptr();""")
    change(p, "        let (lo, hi) = (lo.as_mut_ptr(), hi.as_mut_ptr());",
           "        hi[tail] = base as u32;\n        let (lo, hi) = (lo.as_mut_ptr(), hi.as_mut_ptr());")
    change(p, "let (mut f, mut g) = (len, len.add(alpha - 1));", "let (mut f, mut g) = (len, len.add(prefix - 1));")
    change(p, "first + (alpha as u32 - 1) * L::STEP", "first + (prefix as u32 - 1) * L::STEP")

def tighter(src):
    """Upper bound for both dense and fallback paths, with one batch of slack."""
    p = src / "joined/dense.rs"
    change(p, """        // records (see 'many'). Each symbol can begin at most one strip.
        // A split at the primary row can add one more. Replays rewind,""",
        """        // records (see 'many'). As in the row bound, strip literals
        // are at least five symbols apart. Each has four run digits or
        // more, as even three RUNBs add just 14 rows. At most the last
        // can borrow digits from the next batch. Allow BATCH / 4.
        // A split at the primary row can add one more. Replays rewind,""")
    change(p, "NARROW_STRIPS + 4 + BATCH + 4", "NARROW_STRIPS + 4 + BATCH / 4 + 4")
    change(p, """                self.strips
                    .extend(&r[..end.offset_from(r.as_ptr()) as usize]);""",
           """                self.strips
                    .extend(&r[..end.offset_from(r.as_ptr()) as usize]);
                // Match the batch limit. long_runs can miss only the
                // initial run, the final one and a primary split.
                if self.strips.len() > 3 * (NARROW_STRIPS + 4) {
                    return None;
                }""")

def growth(src):
    p = src / "open.rs"
    change(p, "    fn construct_ranks(", "    #[inline(never)]\n    fn construct_ranks(")
    change(p, """        if self.edges.len() < need {
            self.edges.resize(need, 0);
        }
        self""",
           """        if self.edges.len() < need {
            // A slightly bigger successive block need not double the
            // retained arena. Keep geometric growth past 64K words.
            let cap = self.edges.capacity();
            if cap >= 65_536 && need > cap {
                let target = need.max(cap + cap / 8);
                self.edges.reserve_exact(target - self.edges.len());
            }
            self.edges.resize(need, 0);
        }
        self""")

def reuse(src):
    p = src / "open.rs"
    change(p, """        let mut need = (5 * ns + 4 * Self::nodes_most(ns)).max(m as usize);
        if self.rle_meta.enabled {
            need = need.max(5 * ns + endpoint::PROJECT_WORDS);
        }""", """        // project_gaps is optional. recover_positions uses the
        // ordinary arena and does not need the two arrays of gaps.
        let need = (5 * ns + 4 * Self::nodes_most(ns)).max(m as usize);""")
    for name in ("endpoint.rs", "endpoint/out_scratch_flat.rs"):
        p = src / "open" / name
        s = p.read_text()
        lines = s.splitlines(keepends=True)
        at, = [i for i,line in enumerate(lines) if "use " in line and "PROJECT_WORDS" in line]
        assert lines[at-1].startswith("#[cfg(")
        p.write_text("".join(lines[:at-1] + lines[at+1:]))
    p = src / "open/endpoint/out_scratch_flat/retained.rs"
    change(p, "pub(in crate::open) const PROJECT_WORDS", "#[cfg(test)]\nconst PROJECT_WORDS")

def flags(src):
    """Safe Rust 16-start (and 8-start tail) quartet reduction in scan_long_word_flags."""
    p = src / "open/interval_rle.rs"
    change(p, """    const MASK13: u128 = !0u128 << (13 * 8);
    const LO: u128 = 0x0101_0101_0101_0101_0101_0101_0101_0101;
    const HI: u128 = 0x8080_8080_8080_8080_8080_8080_8080_8080;
    let check16 = |slice: &[u8]| -> bool {
        let u = u128::from_le_bytes(slice.try_into().unwrap());
        let d = u ^ (u >> 8);
        let q = d | (d >> 8) | (d >> 16) | MASK13;
        (q.wrapping_sub(LO) & !q & HI) != 0
    };
    let mut has_int = 0u8;
    let mut i = 0usize;
    let limit = len - 17;
    while i < limit {
        if check16(&bytes[i..i + 16]) {
            has_int = 1;
            break;
        }
        i += 13;
    }
    if has_int == 0 && check16(&bytes[limit..limit + 16]) {
        has_int = 1;
    }
    (has_int << 3) | suff""", """    let body = &bytes[..len - 1];
    let n = body.len() - 3;
    let a = &body[..n];
    let b = &body[1..n + 1];
    let c = &body[2..n + 2];
    let d = &body[3..n + 3];
    let mut hit = false;
    let mut ca = a.chunks_exact(16);
    let mut cb = b.chunks_exact(16);
    let mut cc = c.chunks_exact(16);
    let mut cd = d.chunks_exact(16);
    for (((xa, xb), xc), xd) in (&mut ca).zip(&mut cb).zip(&mut cc).zip(&mut cd) {
        let mut any = false;
        for j in 0..16 {
            any |= (xa[j] == xb[j]) & (xc[j] == xd[j]) & (xa[j] == xc[j]);
        }
        if any {
            hit = true;
            break;
        }
    }
    if !hit {
        let mut ea = ca.remainder().chunks_exact(8);
        let mut eb = cb.remainder().chunks_exact(8);
        let mut ec = cc.remainder().chunks_exact(8);
        let mut ed = cd.remainder().chunks_exact(8);
        for (((xa, xb), xc), xd) in (&mut ea).zip(&mut eb).zip(&mut ec).zip(&mut ed) {
            let mut any = false;
            for j in 0..8 {
                any |= (xa[j] == xb[j]) & (xc[j] == xd[j]) & (xa[j] == xc[j]);
            }
            if any {
                hit = true;
                break;
            }
        }
        if !hit {
            for (((&x0, &x1), &x2), &x3) in ea
                .remainder()
                .iter()
                .zip(eb.remainder())
                .zip(ec.remainder())
                .zip(ed.remainder())
            {
                if (x0 == x1) & (x2 == x3) & (x0 == x2) {
                    hit = true;
                    break;
                }
            }
        }
    }
    (u8::from(hit) << 3) | suff""")

ARMS = {"G": [], "C": [cap], "B": [cap, borrow],
        "H": [cap, skip], "P": [cap, position], "T": [cap, skip, tails],
        "U": [cap, skip, fold],
        "K": [cap, skip, tails, tighter, growth],
        "X": [cap, skip, tails, tighter, position, reuse, growth],
        "Z": [cap, skip, tails, tighter, growth, flags],
        "Y": [cap, skip, tails, tighter, position, growth]}

def make(tree, arm, apart=False):
    assert not tree.exists()
    guarded.build(tree, apart)
    expected = ("4d2801a2a3475486065ef0e8c005ae7a0a5501ea0979765ec30634f02c304a5a"
                if apart else "15a4ae5d7080527c598b51f419bc3730b14c2f783d35af7c8e482e6cbbbcba98")
    assert guarded.v5.join.identity(tree) == expected
    for transform in ARMS[arm]:
        transform(tree / "src")
    return guarded.v5.join.identity(tree)

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("arm", choices=ARMS)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--apart", action="store_true")
    args = parser.parse_args()
    print(args.arm, args.apart, make(args.destination.resolve(), args.arm, args.apart))
