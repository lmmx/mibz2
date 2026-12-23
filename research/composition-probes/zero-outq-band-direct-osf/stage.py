"""Stage clean stock and probe crates under target/ for zero-outq-band-direct-osf."""
from pathlib import Path
import shutil
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def stage(dest: Path, stock: bool, with_tests: bool = False):
    dest = dest.resolve()
    if ROOT / "target" not in dest.parents:
        raise ValueError(f"must stage inside {ROOT / 'target'}, got {dest}")
    dest.mkdir(parents=True, exist_ok=True)
    for sub in ["src", "examples", "tests"]:
        p = dest / sub
        if p.exists():
            shutil.rmtree(p)

    for name in ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md"]:
        shutil.copy2(ROOT / name, dest / name)
    shutil.copytree(ROOT / "src", dest / "src")
    (dest / "examples").mkdir()
    if with_tests:
        shutil.copytree(ROOT / "tests", dest / "tests")

    ct = (dest / "Cargo.toml").read_text()
    if not with_tests:
        cut = ct.find("[dev-dependencies]")
        if cut != -1:
            ct = ct[:cut]
    else:
        cuts = [i for i in (ct.find("[[bench]]"), ct.find("[[example]]")) if i != -1]
        if cuts:
            ct = ct[:min(cuts)]
    ct += '\n[[example]]\nname = "bench_probe"\npath = "examples/bench_probe.rs"\n'
    (dest / "Cargo.toml").write_text(ct)

    # Expose decode_fresh_whole_open in src/lib.rs for fresh-Vec whole-output contract (both stock & probe)
    lib_path = dest / "src/lib.rs"
    lib_src = lib_path.read_text()
    expose = """
#[doc(hidden)]
pub fn decode_fresh_whole_open(data: &[u8]) -> Result<Vec<u8>, ErrorKind> {
    let k = Kernels::detect();
    let mut scratch: Scratch<open::OpenCells> = Scratch::default();
    let mut scan = block::ScanScratch::default();
    let mut syms = block::SymBuf::default();
    let mut blocks: Vec<Vec<u8>> = Vec::with_capacity(512);
    let mut pos = 0usize;
    let mut total = 0usize;
    while pos < data.len() {
        if data.len() - pos < 4 || &data[pos..pos + 3] != b"BZh" {
            return Err(ErrorKind::NotBz2);
        }
        let level = (data[pos + 3].wrapping_sub(b'0')) as u32;
        if !(1..=9).contains(&level) {
            return Err(ErrorKind::NotBz2);
        }
        let mut br = bits::Bits::at(data, ((pos + 4) * 8) as u64);
        let mut comb_crc = 0u32;
        loop {
            match block::read_item_compact_with_scratch(&mut br, level, syms, &mut scan) {
                Ok((block::CompactItem::Block(mut b), _)) => {
                    let expected_crc = b.crc;
                    let mut got_syms = block::SymBuf::default();
                    let out = decode_owned(&mut b, k, &mut scratch, |n, s| {
                        got_syms = s;
                        let mut v = Vec::new();
                        v.reserve(n);
                        v
                    })?;
                    syms = if got_syms.bytes.capacity() > 0 {
                        got_syms
                    } else {
                        std::mem::take(&mut b.syms)
                    };
                    comb_crc = comb_crc.rotate_left(1) ^ expected_crc;
                    total += out.len();
                    blocks.push(out);
                }
                Ok((block::CompactItem::End(stream_crc), s)) => {
                    if comb_crc != stream_crc {
                        return Err(ErrorKind::StreamCrc {
                            stored: stream_crc,
                            computed: comb_crc,
                        });
                    }
                    syms = s.unwrap_or_default();
                    pos = br.bit_pos().div_ceil(8) as usize;
                    break;
                }
                Err((e, _)) => return Err(e),
            }
        }
    }
    let mut whole = Vec::with_capacity(total);
    for b in &blocks {
        whole.extend_from_slice(b);
    }
    Ok(whole)
}
"""
    if not stock:
        lib_src = lib_src.replace(
            "pub mod bits;",
            "pub mod probe_cfg;\npub mod bits;",
            1,
        )
    lib_src += expose
    lib_path.write_text(lib_src)

    driver = (HERE / "bench_probe.rs").read_text()
    if stock:
        driver = driver.replace("// PROBE_SET_ARM", 'assert_eq!(arm, "stock");')
    else:
        driver = driver.replace(
            "// PROBE_SET_ARM",
            "mibz2::probe_cfg::set_mode(mibz2::probe_cfg::parse_arm(arm));",
        )
    (dest / "examples/bench_probe.rs").write_text(driver)

    if stock:
        return

    # Copy probe modules into src/
    shutil.copy2(HERE / "probe_cfg.rs", dest / "src/probe_cfg.rs")
    shutil.copy2(HERE / "direct_wire.rs", dest / "src/open/direct_wire.rs")
    shutil.copy2(HERE / "multilane_tour.rs", dest / "src/open/multilane_tour.rs")
    shutil.copy2(HERE / "uninit_out.rs", dest / "src/open/uninit_out.rs")

    # 1. Patch src/open.rs
    open_path = dest / "src/open.rs"
    open_src = open_path.read_text()

    old_k = """    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,"""
    new_k = """    inline16: Vec<[u8; INLINE]>,
    lens: Vec<u8>,
    exact_lens: Vec<u32>,
    uq_spill: uninit_out::UqSpill,
    slot16_ready: bool,"""
    assert old_k in open_src
    open_src = open_src.replace(old_k, new_k, 1)

    old_mod = "mod out_tail_tour;"
    new_mod = "mod direct_wire;\nmod multilane_tour;\nmod out_tail_tour;\nmod uninit_out;"
    assert old_mod in open_src
    open_src = open_src.replace(old_mod, new_mod, 1)

    old_cc = """        // the walk's buffer, `n` bytes and its copies' 16: the queues' until the walk
        out.resize(n as usize + INLINE, 0);
        #[cfg(feature = "ideal-construction")]
        if let Some((lo, hi)) = crate::ideal::construction::keep_interval(records, n, p) {
            return self.construct_in::<INDUCE, QUEUE>(records, n, p, limit, lo, hi, &mut out[..]);
        }
        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {
            self.construct_first_slot8(records, p, cap, &mut out[..])
        } else {"""
    new_cc = """        // M2b: Zero-Zero-Fill Shipped OutQ16 + FlatUninit + TourUninit
        if INDUCE && QUEUE && injective && limit == LIMIT && crate::probe_cfg::has(crate::probe_cfg::M2B_UNINIT_OUTQ) {
            let need = n as usize + INLINE;
            out.clear();
            if out.capacity() < need {
                out.reserve(need);
            }
            // SAFETY: `out.capacity() >= need` and `out.len() == 0`.
            let uninit_slice = unsafe { uninit_out::raw_uninit_slice(out, need) };
            let (f, ns, heads, over) = uninit_out::construct_first_slot8_uninit(
                &mut self.edges, &mut self.uq_spill, records, p, cap, uninit_slice,
            );
            if over || f.m > cap.m || ns > cap.strips {
                return None;
            }
            return Some(self.finish_outq_uninit(&f, ns, n, &heads, out));
        }
        // M1: Strip-only Pass 1 + Direct Interval-Cursor Band Wiring (ZERO OutQ16!)
        if INDUCE && QUEUE && injective && limit == LIMIT && crate::probe_cfg::has(crate::probe_cfg::M1A_DIRECT_WIRE) {
            let (f, ns, mark_thick_rec) = direct_wire::construct_first_strip_only(&mut self.edges, records, p, cap);
            if f.m > cap.m || ns > cap.strips {
                return None;
            }
            if crate::probe_cfg::has(crate::probe_cfg::M2A_UNINIT_OUT) {
                let need = n as usize + INLINE;
                out.clear();
                if out.capacity() < need {
                    out.reserve(need);
                }
                return Some(self.finish_direct_uninit(&f, ns, records, n, p, limit, mark_thick_rec, out));
            }
            if out.len() < n as usize + INLINE {
                out.resize(n as usize + INLINE, 0);
            }
            return Some(self.finish_direct(&f, ns, records, n, p, limit, mark_thick_rec, &mut out[..]));
        }
        // the walk's buffer, `n` bytes and its copies' 16: the queues' until the walk
        out.resize(n as usize + INLINE, 0);
        #[cfg(feature = "ideal-construction")]
        if let Some((lo, hi)) = crate::ideal::construction::keep_interval(records, n, p) {
            return self.construct_in::<INDUCE, QUEUE>(records, n, p, limit, lo, hi, &mut out[..]);
        }
        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {
            self.construct_first_slot8(records, p, cap, &mut out[..])
        } else {"""
    assert old_cc in open_src
    open_src = open_src.replace(old_cc, new_cc, 1)

    finish_direct_code = """
    #[allow(clippy::too_many_arguments)]
    fn finish_direct_common(
        &mut self,
        f: &First,
        _ns: usize,
        records: &[u16],
        _n: u32,
        p: u32,
        limit: u32,
        mark_thick_rec: usize,
        cursors: [usize; 256],
        mut stats: Counts,
    ) -> (Counts, u32, u32) {
        let m = f.m;
        let mark = f.mark;
        stats.bands = self.bands.len();
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }
        stats.table_bytes = 4 * (m as usize + self.extra.len());
        self.predecessor = None;
        if !wide {
            let simd4 = crate::probe_cfg::has(crate::probe_cfg::M1D_DIRECT_SIMD4);
            match (simd4, mark_thick_rec != usize::MAX) {
                (false, false) => direct_wire::wire_direct_from_records::<false, false>(
                    records, &self.bands, &cursors, bits, mark_thick_rec, &mut self.edges[..m as usize],
                ),
                (false, true) => direct_wire::wire_direct_from_records::<false, true>(
                    records, &self.bands, &cursors, bits, mark_thick_rec, &mut self.edges[..m as usize],
                ),
                (true, false) => direct_wire::wire_direct_from_records::<true, false>(
                    records, &self.bands, &cursors, bits, mark_thick_rec, &mut self.edges[..m as usize],
                ),
                (true, true) => direct_wire::wire_direct_from_records::<true, true>(
                    records, &self.bands, &cursors, bits, mark_thick_rec, &mut self.edges[..m as usize],
                ),
            }
        } else {
            let mut cur_c = cursors;
            let mut stream = starts(f.thin);
            let mut j = 0;
            each_run(records, p, limit, |c, _, w, keep| {
                if !keep { return; }
                let a = usize::from(c);
                let mut z = stream[a];
                let end = z + w;
                while z < end {
                    let ci = cur_c[a];
                    let b = self.bands[ci];
                    let bend = b.end();
                    let bstart = if ci == 0 { 0 } else { self.bands[ci - 1].end() };
                    let span = (end.min(bend) - z) as usize;
                    let dest = (b.dst() + (z - bstart)) as usize;
                    let bcode = b.code();
                    self.extra[dest..dest + span].fill(bcode);
                    let mut value = j;
                    for e in &mut self.edges[dest..dest + span] {
                        *e = value;
                        value = value.wrapping_add(1);
                    }
                    j += span as u32;
                    z += span as u32;
                    cur_c[a] += usize::from(z == bend);
                }
                stream[a] = end;
            });
        }
        (stats, mark, bits)
    }

    fn prep_direct_strips(&mut self, f: &First, ns: usize, n: u32) -> Counts {
        let stats = Counts {
            n: n as usize,
            runs: f.runs,
            retained: f.m as usize,
            thick: ns,
            ..Counts::default()
        };
        let all = std::array::from_fn(|a| f.thin[a] + f.thick_rows[a]);
        assert!(f.m > 0 && all.iter().sum::<u32>() == n);
        let first = starts(all);
        let mut write = starts(f.thick);
        let need = self.arena_words(ns, f.m as usize);
        if self.edges.len() < need {
            let add = need - self.edges.len();
            self.edges.reserve_exact(add);
            self.edges.resize(need, 0);
        }
        {
            let (strips_raw, rest_edges) = self.edges.split_at_mut(3 * ns);
            let image_order = &mut rest_edges[..ns];
            for i in 0..ns {
                let sw = &mut strips_raw[3 * i..3 * i + 3];
                let byte = (sw[2] & 0xFF) as u8;
                let a = usize::from(byte);
                sw[1] += first[a];
                image_order[write[a] as usize] = i as u32;
                write[a] += 1;
            }
        }
        self.bands.clear();
        self.spelling.clear();
        if n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }
        self.offsets.clear();
        stats
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_direct(
        &mut self,
        f: &First,
        ns: usize,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        mark_thick_rec: usize,
        out: &mut [u8],
    ) -> (Counts, u32, u32) {
        let mut stats = self.prep_direct_strips(f, ns, n);
        let cursors = self.induced_out_scratch_flat(ns, n, &f.thin, &mut stats, out);
        self.finish_direct_common(f, ns, records, n, p, limit, mark_thick_rec, cursors, stats)
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_direct_uninit(
        &mut self,
        f: &First,
        ns: usize,
        records: &[u16],
        n: u32,
        p: u32,
        limit: u32,
        mark_thick_rec: usize,
        out: &mut Vec<u8>,
    ) -> (Counts, u32, u32) {
        let mut stats = self.prep_direct_strips(f, ns, n);
        let need = n as usize + INLINE;
        // SAFETY: `construct_capped` ensured `out.capacity() >= need`.
        let uninit_slice = unsafe { uninit_out::raw_uninit_slice(out, need) };
        let cursors = self.induced_out_scratch_flat_uninit(ns, n, &f.thin, &mut stats, uninit_slice);
        self.finish_direct_common(f, ns, records, n, p, limit, mark_thick_rec, cursors, stats)
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_outq_uninit(
        &mut self,
        f: &First,
        ns: usize,
        n: u32,
        heads: &uninit_out::UqHeads,
        out: &mut Vec<u8>,
    ) -> (Counts, u32, u32) {
        let mut stats = self.prep_direct_strips(f, ns, n);
        let need = n as usize + INLINE;
        // SAFETY: `construct_capped` ensured `out.capacity() >= need` and `out.len() == 0`.
        let uninit_slice = unsafe { uninit_out::raw_uninit_slice(out, need) };
        let free_off = heads.free_offset();
        let cursors = self.induced_out_scratch_flat_uninit(
            ns, n, &f.thin, &mut stats, &mut uninit_slice[free_off..],
        );
        let m = f.m;
        let mark = f.mark;
        stats.bands = self.bands.len();
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;
        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        if wide {
            self.extra.resize(m as usize, 0);
        }
        stats.table_bytes = 4 * (m as usize + self.extra.len());
        self.predecessor = None;
        uninit_out::wire_fwd_edges_uninit(
            uninit_slice,
            &self.uq_spill,
            heads,
            &self.bands,
            &cursors,
            bits,
            wide,
            &mut self.edges,
            &mut self.extra,
        );
        (stats, mark, bits)
    }
"""
    anchor_fw = "    #[allow(clippy::too_many_arguments)]\n    fn finish_with<"
    assert anchor_fw in open_src
    open_src = open_src.replace(anchor_fw, finish_direct_code + "\n" + anchor_fw, 1)

    old_iota = """                let cur = s.cur as usize;
                outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                slots[a].cur = next_cur;"""
    new_iota = """                let cur = s.cur as usize;
                if crate::probe_cfg::has(crate::probe_cfg::M1C_OUTQ_NARROW) {
                    if w == 1 {
                        let b = (m as u16).to_le_bytes();
                        out[cur] = b[0];
                        out[cur + 1] = b[1];
                    } else if w == 2 {
                        let lo = m as u16;
                        let v = u32::from(lo) | (u32::from(lo.wrapping_add(1)) << 16);
                        out[cur..cur + 4].copy_from_slice(&v.to_le_bytes());
                    } else {
                        outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                    }
                } else {
                    outq::write_iota16(&mut out[cur..cur + 32], m as u16);
                }
                slots[a].cur = next_cur;"""
    assert old_iota in open_src
    open_src = open_src.replace(old_iota, new_iota, 1)

    old_walk = """        #[cfg(feature = "out-scratch-flat")]
        if self.tour.try_walk(
            &mut self.edges[..m],
            self.predecessor.is_none() && self.extra.is_empty(),
            mark,
            bits,
            &self.inline16,
            &self.lens,
            &self.spelling,
            n,
            out,
        ) {
            return;
        }"""
    new_walk = """        #[cfg(feature = "out-scratch-flat")]
        if self.predecessor.is_none() && self.extra.is_empty() {
            let m2 = crate::probe_cfg::has(crate::probe_cfg::M2A_UNINIT_OUT)
                || crate::probe_cfg::has(crate::probe_cfg::M2B_UNINIT_OUTQ);
            let m3b = crate::probe_cfg::has(crate::probe_cfg::M3B_COMPACT_DICT) && self.slot16_ready;
            let m3e = crate::probe_cfg::has(crate::probe_cfg::M3E_INLINE_LONG);
            let m3f = crate::probe_cfg::has(crate::probe_cfg::M3F_2LANE_LEAN);
            if m2 {
                let ok = match (m3b, m3e) {
                    (false, false) => self.tour.try_walk_uninit::<false, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (false, true) => self.tour.try_walk_uninit::<false, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (true, false) => self.tour.try_walk_uninit::<true, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (true, true) => self.tour.try_walk_uninit::<true, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                };
                if ok {
                    return;
                }
                // Restore safe initialized buffer before any fallback walk!
                if out.len() < n + INLINE {
                    out.resize(n + INLINE, 0);
                }
            } else if m3f && self.exact_lens.len() == self.lens.len() {
                let ok = match (m3b, m3e) {
                    (false, false) => self.tour.try_walk_2lane::<false, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.exact_lens, &self.spelling, n, out,
                    ),
                    (false, true) => self.tour.try_walk_2lane::<false, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.exact_lens, &self.spelling, n, out,
                    ),
                    (true, false) => self.tour.try_walk_2lane::<true, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.exact_lens, &self.spelling, n, out,
                    ),
                    (true, true) => self.tour.try_walk_2lane::<true, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.exact_lens, &self.spelling, n, out,
                    ),
                };
                if ok {
                    return;
                }
            } else if m3b || m3e {
                let ok = match (m3b, m3e) {
                    (false, true) => self.tour.try_walk_refined::<false, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (true, false) => self.tour.try_walk_refined::<true, false>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (true, true) => self.tour.try_walk_refined::<true, true>(
                        &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                    ),
                    (false, false) => unreachable!(),
                };
                if ok {
                    return;
                }
            } else if self.tour.try_walk(
                &mut self.edges[..m], true, mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
            ) {
                return;
            }
        }
        // Ensure `out` is initialized if M2a fell back past `try_walk_uninit`
        if out.len() < n + INLINE {
            out.resize(n + INLINE, 0);
        }"""
    assert old_walk in open_src
    open_src = open_src.replace(old_walk, new_walk, 1)
    open_path.write_text(open_src)

    # 2. Patch src/open/out_tail_tour.rs
    tour_path = dest / "src/open/out_tail_tour.rs"
    tour_src = tour_path.read_text()
    arena_ext = """
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_uninit<const SLOT16: bool, const INLINE_LONG: bool>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        super::uninit_out::try_walk_uninit::<SLOT16, INLINE_LONG>(
            &mut self.next_page, links, root, bits, slots, widths, long, n, out,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_2lane<const SLOT16: bool, const INLINE_LONG: bool>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        exact_lens: &[u32],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        super::multilane_tour::try_walk_2lane_lean::<SLOT16, INLINE_LONG>(
            &mut self.next_page, links, root, bits, slots, widths, exact_lens, long, n, out,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk_refined<const SLOT16: bool, const INLINE_LONG: bool>(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        let m = links.len();
        if !(N..=900_000).contains(&m) || root as usize >= m || !(1..=20).contains(&bits) {
            return false;
        }
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if widths.len() > stop as usize || m > (1usize << bits) {
            return false;
        }
        let max_pages = m / PAGE_CODES + N + 2;
        if max_pages >= usize::from(NONE_PAGE) || max_pages * U16_PAGE_BYTES > n {
            return false;
        }
        if out.len() < n + INLINE {
            out.resize(n + INLINE, 0);
        }
        self.next_page.clear();
        let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
        let initial: [u32; N] = std::array::from_fn(|i| {
            let a = at[i];
            std::mem::replace(&mut links[a], (stop << bits) | a as u32)
        });
        let mut seg_head = [NONE_PAGE; N];
        let mut seg_tail = [NONE_PAGE; N];
        let mut seg_tail_len = [0u16; N];
        let phase1 = self.run_out_u16_v2(
            links, &initial, root, bits, stop, n, max_pages, out,
            &mut seg_head, &mut seg_tail, &mut seg_tail_len,
        );
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }
        let Some((path, num_pages)) = phase1 else {
            return false;
        };
        let safe_top = n - num_pages * U16_PAGE_BYTES;
        super::multilane_tour::spell_serial_refined::<SLOT16, INLINE_LONG>(
            &self.next_page, &path, &seg_head, &seg_tail, &seg_tail_len,
            safe_top, slots, widths, long, n, out, links,
        )
    }
"""
    anchor_tw = "    pub(super) fn try_walk("
    assert anchor_tw in tour_src
    tour_src = tour_src.replace(anchor_tw, arena_ext + "\n" + anchor_tw, 1)
    tour_path.write_text(tour_src)

    # 3. Patch src/open/endpoint/out_scratch_flat.rs for exact_lens + M3b short dedup + M2a FlatUninit
    osf_path = dest / "src/open/endpoint/out_scratch_flat.rs"
    osf_src = osf_path.read_text()

    # Clear exact_lens in induced_inline_short_with
    osf_src = osf_src.replace(
        """        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;""",
        """        let Kernel {
            endpoint,
            bands,
            spelling,
            edges,
            inline16,
            lens,
            exact_lens,
            slot16_ready,
            ..
        } = self;""",
        1,
    )
    osf_src = osf_src.replace(
        "        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);",
        "        exact_lens.clear();\n        *slot16_ready = false;\n        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);",
        1,
    )

    # Destructure exact_lens in induced_out_scratch_flat_with
    osf_src = osf_src.replace(
        """        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            ..
        } = self;""",
        """        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            exact_lens,
            slot16_ready,
            ..
        } = self;""",
        1,
    )

    # Patch sealing block in induced_out_scratch_flat_with
    old_seal_start = "        // `hdr` (`edges[0..4*ns]`) is dead now that nodes are built; reuse for 4 KiB LONG dedup!"
    old_seal_end = "        Some(cursors)\n    }"
    i0 = osf_src.index(old_seal_start)
    i1 = osf_src.index(old_seal_end, i0) + len(old_seal_end)
    new_seal = r"""        let use_compact_dict = crate::probe_cfg::has(crate::probe_cfg::M3B_COMPACT_DICT);
        *slot16_ready = use_compact_dict;
        let need_exact_lens = crate::probe_cfg::has(crate::probe_cfg::M3A_SEG_OFF_4LANE)
            || crate::probe_cfg::has(crate::probe_cfg::M3F_2LANE_LEAN);

        const LONG_TABLE: usize = 1024;
        const SHORT_TABLE: usize = 2048;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(live_nodes_words);
        let (long_table, short_table) = if use_compact_dict && header.len() >= LONG_TABLE + SHORT_TABLE {
            header[..LONG_TABLE + SHORT_TABLE].fill(0);
            let (lt, st) = header.split_at_mut(LONG_TABLE);
            (lt, &mut st[..SHORT_TABLE])
        } else if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            (&mut header[..LONG_TABLE], &mut [][..])
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            (&mut tail[..LONG_TABLE], &mut [][..])
        } else {
            (&mut [][..], &mut [][..])
        };

        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        if use_compact_dict {
            for slot in &mut inline16[..256] {
                slot[15] = 1;
            }
        }
        exact_lens.clear();
        if need_exact_lens {
            if exact_lens.capacity() < 2048 {
                exact_lens.reserve_exact(2048 - exact_lens.capacity());
            }
            exact_lens.resize(256, 1);
        }

        const SHORT_MASKS: [u128; 16] = [
            0, 0xFF, 0xFFFF, 0xFF_FFFF, 0xFFFF_FFFF, 0xFF_FFFF_FFFF, 0xFFFF_FFFF_FFFF,
            0xFF_FFFF_FFFF_FFFF, 0xFFFF_FFFF_FFFF_FFFF, 0xFF_FFFF_FFFF_FFFF_FFFF,
            0xFFFF_FFFF_FFFF_FFFF_FFFF, 0xFF_FFFF_FFFF_FFFF_FFFF_FFFF,
            0xFFFF_FFFF_FFFF_FFFF_FFFF_FFFF, 0xFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF,
            0xFFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF, 0xFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF,
        ];

        let max_inline_wlen = if use_compact_dict { INLINE - 1 } else { INLINE };
        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = live[id as usize * L::STRIDE + L::STRIDE - 2];
                let node_word = live[id as usize * L::STRIDE + L::STRIDE - 1];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                let (p, wlen) = tape.get(node_word);
                let code = if wlen == 0 {
                    a as u32
                } else if wlen < max_inline_wlen {
                    let out_len = wlen + 1;
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    if use_compact_dict {
                        let key = (u128::from_le_bytes(arr) & SHORT_MASKS[out_len])
                            | ((out_len as u128) << 120);
                        let arr_clean = key.to_le_bytes();
                        if !short_table.is_empty() {
                            let lo = key as u64;
                            let hi = (key >> 64) as u64;
                            let h = (lo ^ hi.rotate_left(17)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                            let idx = ((h >> 53) as usize) & (SHORT_TABLE - 1);
                            let old = short_table[idx] as usize;
                            if old != 0 && inline16[old] == arr_clean {
                                old as u32
                            } else {
                                let code = lens.len() as u32;
                                inline16.push(arr_clean);
                                lens.push(out_len as u8);
                                if need_exact_lens {
                                    exact_lens.push(out_len as u32);
                                }
                                short_table[idx] = code;
                                code
                            }
                        } else {
                            let code = lens.len() as u32;
                            inline16.push(arr_clean);
                            lens.push(out_len as u8);
                            if need_exact_lens {
                                exact_lens.push(out_len as u32);
                            }
                            code
                        }
                    } else {
                        let code = lens.len() as u32;
                        inline16.push(arr);
                        lens.push(out_len as u8);
                        if need_exact_lens {
                            exact_lens.push(out_len as u32);
                        }
                        code
                    }
                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));
                    spelling.push(a as u8);
                    let full_len = spelling.len() - start;
                    if !long_table.is_empty() {
                        let bytes = &spelling[start..];
                        let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                        let old = long_table[idx] as usize;
                        if old != 0
                            && lens[old] == LONG
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            spelling.truncate(start);
                            old as u32
                        } else {
                            let code = lens.len() as u32;
                            let mut slot = super::super::long_slot(start as u32, spelling.len() as u32);
                            if use_compact_dict {
                                slot[15] = LONG;
                            }
                            inline16.push(slot);
                            lens.push(LONG);
                            if need_exact_lens {
                                exact_lens.push(full_len as u32);
                            }
                            long_table[idx] = code;
                            code
                        }
                    } else {
                        let code = lens.len() as u32;
                        let mut slot = super::super::long_slot(start as u32, spelling.len() as u32);
                        if use_compact_dict {
                            slot[15] = LONG;
                        }
                        inline16.push(slot);
                        lens.push(LONG);
                        if need_exact_lens {
                            exact_lens.push(full_len as u32);
                        }
                        code
                    }
                };
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(live, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);

        Some(cursors)
    }"""
    osf_src = osf_src[:i0] + new_seal + osf_src[i1:]

    # Append FlatUninit elimination wrapper (`induced_out_scratch_flat_uninit`) at end of out_scratch_flat.rs
    uninit_elim = r"""
impl Kernel {
    pub(in crate::open) fn induced_out_scratch_flat_uninit(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        scratch_out: &mut [std::mem::MaybeUninit<u8>],
    ) -> [usize; 256] {
        let most = Self::nodes_most(ns);
        let res = if self.wide(ns) {
            self.induced_out_scratch_flat_uninit_with::<Wide>(ns, n, thin, stats, most, scratch_out)
        } else {
            self.induced_out_scratch_flat_uninit_with::<Narrow>(ns, n, thin, stats, most, scratch_out)
        };
        match res {
            Some(cursors) => cursors,
            None => {
                self.bands.clear();
                self.spelling.clear();
                self.induced_inline_short(ns, n, thin, stats)
            }
        }
    }

    fn induced_out_scratch_flat_uninit_with<L: Links>(
        &mut self,
        ns: usize,
        n: u32,
        thin: &[u32; 256],
        stats: &mut Counts,
        most: usize,
        scratch_out: &mut [std::mem::MaybeUninit<u8>],
    ) -> Option<[usize; 256]> {
        let tape = super::super::uninit_out::FlatUninit::create(scratch_out)?;
        let Kernel {
            bands,
            spelling,
            edges,
            inline16,
            lens,
            exact_lens,
            slot16_ready,
            ..
        } = self;
        let nodes_words = L::STRIDE * most;
        assert!(edges.len() >= 4 * ns + nodes_words);
        let (hdr, arena) = edges.split_at_mut(4 * ns);
        let (strips_raw, image_order) = hdr.split_at_mut(3 * ns);
        let mut e = FlatUninitElim::<L> {
            a: arena,
            tape,
            nodes: 0,
            _links: std::marker::PhantomData,
        };
        e.node(0, 0);
        let mut widest = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            e.node(s.width, flat_atom(s.byte));
            widest = widest.max(s.width);
        }
        let (mut terminals, mut order) = ([(0, 0); 2], [(0, 0); 2]);
        let mut x = 0;
        for i in 0..ns {
            let s = Strip::unpack(&strips_raw[3 * i..3 * i + 3]);
            if x < s.from {
                widest = widest.max(s.from - x);
                let id = e.node(s.from - x, 0);
                e.append_to(&mut order[0], id, 0);
                e.append_to(&mut terminals[1], id, 1);
            }
            e.append_to(&mut order[0], i as u32 + 1, 0);
            x = s.from + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[0], id, 0);
            e.append_to(&mut terminals[1], id, 1);
        }
        x = 0;
        for &i in image_order.iter() {
            let idx = i as usize;
            let s = Strip::unpack(&strips_raw[3 * idx..3 * idx + 3]);
            if x < s.to {
                widest = widest.max(s.to - x);
                let id = e.node(s.to - x, 0);
                e.append_to(&mut order[1], id, 1);
                e.append_to(&mut terminals[0], id, 0);
            }
            e.append_to(&mut order[1], i + 1, 1);
            x = s.to + s.width;
        }
        if x < n {
            widest = widest.max(n - x);
            let id = e.node(n - x, 0);
            e.append_to(&mut order[1], id, 1);
            e.append_to(&mut terminals[0], id, 0);
        }
        stats.open_nodes = e.nodes as usize - 1;
        for side in 0..2 {
            e.close(side, terminals[side], order[side]);
        }
        let (mut remaining, mut steps) = (n, 0);
        let spirals = widest > CERTIFIED_WIDTH;
        stats.spirals = spirals;
        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
        stats.steps = steps;
        if e.tape.failed {
            return None;
        }
        e.assign_bottom(stats.retained as u32);
        let live_nodes_words = L::STRIDE * e.nodes as usize;
        let tape = e.tape;

        let use_compact_dict = crate::probe_cfg::has(crate::probe_cfg::M3B_COMPACT_DICT);
        *slot16_ready = use_compact_dict;
        const LONG_TABLE: usize = 1024;
        const SHORT_TABLE: usize = 2048;
        let (header, arena) = edges.split_at_mut(4 * ns);
        let (live, tail) = arena.split_at_mut(live_nodes_words);
        let (long_table, short_table) = if use_compact_dict && header.len() >= LONG_TABLE + SHORT_TABLE {
            header[..LONG_TABLE + SHORT_TABLE].fill(0);
            let (lt, st) = header.split_at_mut(LONG_TABLE);
            (lt, &mut st[..SHORT_TABLE])
        } else if header.len() >= LONG_TABLE {
            header[..LONG_TABLE].fill(0);
            (&mut header[..LONG_TABLE], &mut [][..])
        } else if tail.len() >= LONG_TABLE {
            tail[..LONG_TABLE].fill(0);
            (&mut tail[..LONG_TABLE], &mut [][..])
        } else {
            (&mut [][..], &mut [][..])
        };

        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        if use_compact_dict {
            for slot in &mut inline16[..256] {
                slot[15] = 1;
            }
        }
        exact_lens.clear();

        const SHORT_MASKS: [u128; 16] = [
            0, 0xFF, 0xFFFF, 0xFF_FFFF, 0xFFFF_FFFF, 0xFF_FFFF_FFFF, 0xFFFF_FFFF_FFFF,
            0xFF_FFFF_FFFF_FFFF, 0xFFFF_FFFF_FFFF_FFFF, 0xFF_FFFF_FFFF_FFFF_FFFF,
            0xFFFF_FFFF_FFFF_FFFF_FFFF, 0xFF_FFFF_FFFF_FFFF_FFFF_FFFF,
            0xFFFF_FFFF_FFFF_FFFF_FFFF_FFFF, 0xFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF,
            0xFFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF, 0xFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF,
        ];
        let max_inline_wlen = if use_compact_dict { INLINE - 1 } else { INLINE };
        let mut cursors = [0; 256];
        let mut id = L::next(live, 0, 0);
        let mut in_node = 0;
        let mut k = 0;
        for a in 0..256 {
            cursors[a] = bands.len();
            let end = k + thin[a];
            while k < end {
                let node_width = live[id as usize * L::STRIDE + L::STRIDE - 2];
                let node_word = live[id as usize * L::STRIDE + L::STRIDE - 1];
                let width = (end - k).min(node_width - in_node);
                assert!(width > 0);
                let dst = live[id as usize * L::STRIDE + L::BOTTOM] + in_node;
                let (p, wlen) = tape.get(node_word);
                let code = if wlen == 0 {
                    a as u32
                } else if wlen < max_inline_wlen {
                    let out_len = wlen + 1;
                    let mut arr = tape.short_array(p);
                    arr[wlen] = a as u8;
                    if use_compact_dict {
                        let key = (u128::from_le_bytes(arr) & SHORT_MASKS[out_len])
                            | ((out_len as u128) << 120);
                        let arr_clean = key.to_le_bytes();
                        if !short_table.is_empty() {
                            let lo = key as u64;
                            let hi = (key >> 64) as u64;
                            let h = (lo ^ hi.rotate_left(17)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                            let idx = ((h >> 53) as usize) & (SHORT_TABLE - 1);
                            let old = short_table[idx] as usize;
                            if old != 0 && inline16[old] == arr_clean {
                                old as u32
                            } else {
                                let code = lens.len() as u32;
                                inline16.push(arr_clean);
                                lens.push(out_len as u8);
                                short_table[idx] = code;
                                code
                            }
                        } else {
                            let code = lens.len() as u32;
                            inline16.push(arr_clean);
                            lens.push(out_len as u8);
                            code
                        }
                    } else {
                        let code = lens.len() as u32;
                        inline16.push(arr);
                        lens.push(out_len as u8);
                        code
                    }
                } else {
                    let start = spelling.len();
                    spelling.extend_from_slice(tape.bytes(p, wlen));
                    spelling.push(a as u8);
                    if !long_table.is_empty() {
                        let bytes = &spelling[start..];
                        let idx = long_hash(bytes) as usize & (LONG_TABLE - 1);
                        let old = long_table[idx] as usize;
                        if old != 0
                            && lens[old] == LONG
                            && super::super::long_word(&inline16[old], spelling) == bytes
                        {
                            spelling.truncate(start);
                            old as u32
                        } else {
                            let code = lens.len() as u32;
                            let mut slot = super::super::long_slot(start as u32, spelling.len() as u32);
                            if use_compact_dict {
                                slot[15] = LONG;
                            }
                            inline16.push(slot);
                            lens.push(LONG);
                            long_table[idx] = code;
                            code
                        }
                    } else {
                        let code = lens.len() as u32;
                        let mut slot = super::super::long_slot(start as u32, spelling.len() as u32);
                        if use_compact_dict {
                            slot[15] = LONG;
                        }
                        inline16.push(slot);
                        lens.push(LONG);
                        code
                    }
                };
                bands.push(Band::new(k + width, dst, code));
                in_node += width;
                k += width;
                if in_node == node_width {
                    id = L::next(live, id, 0);
                    in_node = 0;
                }
            }
        }
        assert_eq!(id, 0);
        Some(cursors)
    }
}

struct FlatUninitElim<'a, 'b, L: Links> {
    a: &'a mut [u32],
    tape: super::super::uninit_out::FlatUninit<'b>,
    nodes: u32,
    _links: std::marker::PhantomData<L>,
}

impl<'a, 'b, L: Links> FlatUninitElim<'a, 'b, L> {
    #[inline(always)]
    fn width(&self, id: u32) -> u32 { self.a[id as usize * L::STRIDE + L::STRIDE - 2] }
    #[inline(always)]
    fn set_width(&mut self, id: u32, w: u32) { self.a[id as usize * L::STRIDE + L::STRIDE - 2] = w; }
    #[inline(always)]
    fn word(&self, id: u32) -> u32 { self.a[id as usize * L::STRIDE + L::STRIDE - 1] }
    #[inline(always)]
    fn set_word(&mut self, id: u32, w: u32) { self.a[id as usize * L::STRIDE + L::STRIDE - 1] = w; }
    #[inline(always)]
    fn set_bottom(&mut self, id: u32, x: u32) { self.a[id as usize * L::STRIDE + L::BOTTOM] = x; }

    fn assign_bottom(&mut self, rows: u32) {
        let mut first = L::next(self.a, 0, 1);
        let mut last = L::prev(self.a, 0, 1);
        let (mut lo, mut hi) = (0, rows);
        while first != last {
            let next = L::next(self.a, first, 1);
            let prev = L::prev(self.a, last, 1);
            let width = self.width(first);
            hi -= self.width(last);
            self.set_bottom(first, lo);
            self.set_bottom(last, hi);
            lo += width;
            if next == last { assert_eq!(lo, hi); return; }
            first = next;
            last = prev;
        }
        if first != 0 { self.set_bottom(first, lo); lo += self.width(first); }
        assert_eq!(lo, hi);
    }

    fn node(&mut self, width: u32, word: u32) -> u32 {
        let id = self.nodes; self.nodes += 1;
        self.set_width(id, width); self.set_word(id, word); id
    }
    #[inline(always)]
    fn append_to(&mut self, list: &mut (u32, u32), id: u32, side: usize) {
        let (head, tail) = list;
        if *tail == 0 { *head = id; } else { L::set_next(self.a, *tail, side, id); }
        L::set_prev(self.a, id, side, *tail);
        *tail = id;
    }
    fn close(&mut self, side: usize, first: (u32, u32), second: (u32, u32)) {
        let mut prev = 0;
        for (head, tail) in [first, second] {
            if tail == 0 { continue; }
            L::set_next(self.a, prev, side, head);
            L::set_prev(self.a, head, side, prev);
            prev = tail;
        }
        L::set_next(self.a, prev, side, 0);
        L::set_prev(self.a, 0, side, prev);
    }
    #[inline(always)]
    fn cut(&mut self, id: u32, side: usize) {
        let (p, n) = (L::prev(self.a, id, side), L::next(self.a, id, side));
        L::set_next(self.a, p, side, n); L::set_prev(self.a, n, side, p);
    }
    #[inline(always)]
    fn pop_tail(&mut self, id: u32, side: usize) {
        let prev = L::prev(self.a, id, side);
        L::set_next(self.a, prev, side, 0); L::set_prev(self.a, 0, side, prev);
    }
    #[inline(always)]
    fn insert(&mut self, at: u32, id: u32, side: usize) {
        let next = L::next(self.a, at, side);
        L::set_prev(self.a, id, side, at); L::set_next(self.a, id, side, next);
        L::set_next(self.a, at, side, id); L::set_prev(self.a, next, side, id);
    }
    fn power(&mut self, word: u32, q: u32) -> u32 {
        let (mut acc, mut base, mut e) = (0, word, q);
        loop {
            if e & 1 == 1 { acc = self.tape.put(acc, base); }
            e >>= 1;
            if e == 0 || self.tape.failed { break acc; }
            base = self.tape.put(base, base);
            if self.tape.failed { break 0; }
        }
    }
    fn eliminate<const SPIRALS: bool>(&mut self, remaining: &mut u32, steps: &mut usize) {
        let (mut left, mut taken) = (*remaining, *steps);
        while left != 0 && !self.tape.failed {
            let (x, y) = (L::prev(self.a, 0, 0), L::prev(self.a, 0, 1));
            let (aw, bw) = (self.width(x), self.width(y));
            if SPIRALS && x != y {
                if aw > bw && L::prev(self.a, y, 1) == x && (aw - 1) / bw >= 2 {
                    let q = (aw - 1) / bw;
                    let head = self.power(self.word(x), q);
                    let word = self.tape.put(head, self.word(y));
                    self.set_word(y, word); self.set_width(x, aw - q * bw);
                    left -= q * bw; taken += q as usize; continue;
                }
                if aw < bw && L::prev(self.a, x, 0) == y && (bw - 1) / aw >= 2 {
                    let q = (bw - 1) / aw;
                    let tail = self.power(self.word(y), q);
                    let word = self.tape.put(self.word(x), tail);
                    self.set_word(x, word); self.set_width(y, bw - q * aw);
                    left -= q * aw; taken += q as usize; continue;
                }
            }
            let w = aw.min(bw);
            left -= w; taken += 1;
            if x == y { self.pop_tail(x, 0); self.pop_tail(x, 1); continue; }
            let word = self.tape.put(self.word(x), self.word(y));
            if aw <= bw {
                self.pop_tail(x, 0); self.insert(y, x, 0); self.set_word(x, word);
                if aw == bw { self.cut(y, 0); self.pop_tail(y, 1); }
                else { self.set_width(y, bw - w); }
            } else {
                self.pop_tail(y, 1); self.insert(x, y, 1); self.set_word(y, word);
                self.set_width(x, aw - w);
            }
        }
        (*remaining, *steps) = (left, taken);
    }
}
"""
    osf_src += uninit_elim
    osf_path.write_text(osf_src)


if __name__ == "__main__":
    dest = Path(sys.argv[1])
    stock = sys.argv[2] == "stock"
    with_tests = "--tests" in sys.argv[3:]
    stage(dest, stock, with_tests=with_tests)
