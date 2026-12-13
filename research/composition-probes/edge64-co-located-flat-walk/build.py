"""Build isolated stock, edge64 overlay, diag/census, and test_edge binaries outside repo `src/`."""

import hashlib
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PR3072 = ROOT / "research" / "composition-probes" / "flat-spelling-tour-factorial"
BASE = ROOT / "target" / "edge64-flat" / "build"
BIN = ROOT / "target" / "edge64-flat" / "bin"

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-Cdebuginfo=line-tables-only",
    "--cfg",
    'feature="pooled-division"',
]

OUTQ_WIRE64 = r"""
#[inline(always)]
fn fill_fwd_4_u64(dst: &mut [u64], src: &[u8], hi: u64) {
    let w = u64::from_le_bytes([
        src[0], src[1], src[2], src[3], src[4], src[5], src[6], src[7],
    ]);
    dst[0] = hi | (w & 0xFFFF);
    dst[1] = hi | ((w >> 16) & 0xFFFF);
    dst[2] = hi | ((w >> 32) & 0xFFFF);
    dst[3] = hi | (w >> 48);
}

#[inline(always)]
fn fill_fwd_overlap64(dst: &mut [u64], src: &[u8], hi: u64) {
    let n = dst.len();
    if n >= 4 {
        let mut i = 0;
        let limit = n - 4;
        while i < limit {
            fill_fwd_4_u64(&mut dst[i..i + 4], &src[2 * i..2 * i + 8], hi);
            i += 4;
        }
        fill_fwd_4_u64(&mut dst[limit..n], &src[2 * limit..2 * n], hi);
    } else if n >= 2 {
        dst[0] = hi | u64::from(u16::from_le_bytes([src[0], src[1]]));
        dst[1] = hi | u64::from(u16::from_le_bytes([src[2], src[3]]));
        if n == 3 {
            dst[2] = hi | u64::from(u16::from_le_bytes([src[4], src[5]]));
        }
    } else if n == 1 {
        dst[0] = hi | u64::from(u16::from_le_bytes([src[0], src[1]]));
    }
}

#[cold]
#[inline(never)]
fn wire_fwd_slow64<'a, const C: usize, const STRIDE: usize>(
    out: &'a [u8],
    spill: &'a Spill,
    in_out: u32,
    a: usize,
    mut st: CursorState<'a>,
    mut dst: &mut [u64],
    pack: u64,
) -> CursorState<'a> {
    while !dst.is_empty() {
        if st.cur.is_empty() {
            st = cursor_refill::<C, STRIDE>(
                out,
                spill,
                in_out,
                a,
                st.id,
                st.at_end,
                st.read_end,
                st.epoch,
                st.cut,
            );
        }
        let take = dst.len().min(st.cur.len() / 2);
        let (src, rest) = st.cur.split_at(take * 2);
        st.cur = rest;
        let (now, drest) = dst.split_at_mut(take);
        fill_fwd_overlap64(now, src, pack | (u64::from(st.epoch) << 16));
        dst = drest;
    }
    st
}

impl<'a, const C: usize, const STRIDE: usize> ReaderOf<'a, C, STRIDE> {
    #[inline(always)]
    pub(super) fn wire64(&mut self, dst: &mut [u64], pack: u64) {
        let bytes_need = dst.len() * 2;
        if bytes_need <= self.st.cur.len() {
            let (src, rest) = self.st.cur.split_at(bytes_need);
            self.st.cur = rest;
            fill_fwd_overlap64(dst, src, pack | (u64::from(self.st.epoch) << 16));
        } else {
            self.st = wire_fwd_slow64::<C, STRIDE>(
                self.out,
                self.spill,
                self.in_out,
                self.a,
                self.st,
                dst,
                pack,
            );
        }
    }
}
"""

WIRE_FWD_EDGES64 = r"""
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn wire_fwd_edges64<const CHUNK: usize, const STRIDE: usize>(
    out: &[u8],
    spill: &outq::Spill,
    heads: &outq::Heads,
    bands64: &[endpoint::Band64],
    cursors: &[usize; 256],
    edges64: &mut [u64],
) {
    let mut k = 0u32;
    for a in 0..256 {
        let end = cursors.get(a + 1).copied().unwrap_or(bands64.len());
        let bslice = &bands64[cursors[a]..end];
        if bslice.is_empty() {
            continue;
        }
        let mut queue = outq::ReaderOf::<CHUNK, STRIDE>::new(out, spill, heads, a);
        for &b in bslice {
            let bend = b.end;
            let span = (bend - k) as usize;
            let dst = b.dst as usize;
            queue.wire64(&mut edges64[dst..dst + span], b.hi);
            k = bend;
        }
    }
}
"""


def call(args):
    """Run subprocess command and raise on failure."""
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str, expected: int = 1) -> None:
    """Replace an exact expected number of occurrences of `old` with `new` in `path`."""
    text = path.read_text(encoding="utf-8")
    n = text.count(old)
    if n != expected:
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.120}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def patch_overlay(src: Path, diag: bool) -> None:
    """Apply the Edge64 + CompactLongFlat (+ FT ref) overlay to a scratch `src/` copy."""
    # 1. Copy safe overlay modules
    shutil.copy(HERE / "edge64_config.rs", src / "open" / "edge64_config.rs")
    shutil.copy(HERE / "edge64_walk.rs", src / "open" / "edge64_walk.rs")
    ep_dir = src / "open" / "endpoint"
    ep_dir.mkdir(exist_ok=True)
    shutil.copy(PR3072 / "flat_arena.rs", ep_dir / "flat_arena.rs")

    # 2. Append PR #3072 flat_induce.rs (for FT ref) and our compact_flat.rs to endpoint.rs
    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8")
        + "\n"
        + (PR3072 / "flat_induce.rs").read_text(encoding="utf-8")
        + "\n"
        + (HERE / "compact_flat.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    # 3. Add wire64 to outq.rs
    outq = src / "open" / "outq.rs"
    swap(
        outq,
        "#[cfg(test)]\nmod tests {",
        OUTQ_WIRE64 + "\n#[cfg(test)]\nmod tests {",
    )

    # 4. Parameterize lanes.rs with const FLAT_LONG: bool (needed for FT fallback parity)
    lanes = src / "open" / "lanes.rs"
    swap(lanes, "struct Walk<'a> {", "struct Walk<'a, const FLAT_LONG: bool> {")
    swap(lanes, "impl Walk<'_> {", "impl<const FLAT_LONG: bool> Walk<'_, FLAT_LONG> {")
    swap(
        lanes,
        """            if word.is_empty() {
                return;
            }
        }
    }""",
        """            if word.is_empty() {
                break;
            }
        }
        if FLAT_LONG && len == LONG {
            let o = usize::from(lane.off);
            lane.slab[o] = self.inline[code][8];
            let next_o = o + 1;
            lane.off = next_o as u16;
            if next_o == SLAB {
                self.flush_full_chunk(lane);
            }
        }
    }""",
    )
    swap(
        lanes,
        """                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {""",
        """                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    let extra = usize::from(FLAT_LONG);
                    if wlen + extra <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        if FLAT_LONG {
                            lanes[i].slab[o + wlen] = inline[code][8];
                        }
                        off[i] = o + wlen + extra;
                    } else {""",
    )
    swap(lanes, "pub(super) fn walk(", "pub(super) fn walk<const FLAT_LONG: bool>(")
    swap(lanes, "    let mut w = Walk {", "    let mut w = Walk::<FLAT_LONG> {")
    swap(
        lanes,
        "        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);",
        "        emit::<FLAT_LONG>(edges, &[], spelling, inline, lens, n, mark, bits, out);",
        expected=2,
    )

    # 5. Wire Edge64 + CompactLongFlat + FT into open.rs
    open_rs = src / "open.rs"
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        """    lanes: lanes::Arena,
    arena64: edge64_walk::Arena64,
    tour: edge64_config::RefTourArena,
    edges64: Vec<u64>,
    bands64: Vec<endpoint::Band64>,
    compact_dict: endpoint::CompactDict,
    active_mode: u8,
    flat_failed: bool,
    e64_active: bool,""",
    )
    swap(
        open_rs,
        """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
        """        let cur_mode = edge64_config::mode();
        self.active_mode = cur_mode;
        self.flat_failed = false;
        self.e64_active = false;
        edge64_config::record_call();
        let use_flat = INDUCE && cur_mode == edge64_config::MODE_FT;
        let use_compact_u32 = INDUCE
            && (cur_mode == edge64_config::MODE_CF || cur_mode == edge64_config::MODE_CF_SD);
        let try_e64 = INDUCE && QUEUE && edge64_config::is_e64(cur_mode) && !self.wide(ns);
        let need = if INDUCE {
            if use_flat {
                self.arena_words_flat(ns, m as usize)
            } else if use_compact_u32 || try_e64 {
                4 * ns
            } else {
                self.arena_words(ns, m as usize)
            }
        } else {
            4 * ns
        };""",
    )
    swap(
        open_rs,
        """        self.bands.clear();
        self.spelling.clear();
        if INDUCE && n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }""",
        """        self.bands.clear();
        if !use_flat {
            self.spelling.clear();
            if INDUCE && n >= 65_536 {
                self.spelling.reserve_exact(48 * 1024);
            }
        }""",
    )
    induce_anchor = """        let mut cursors = if INDUCE {
            #[cfg(feature = "a6b-endpoint-redesign")]
            if use_redesign {
                self.induced_redesigned(ns, n, &first, &mut write, &thin, &mut stats)
            } else {
                self.induced(ns, n, &thin, &mut stats)
            }
            #[cfg(not(feature = "a6b-endpoint-redesign"))]
            self.induced(ns, n, &thin, &mut stats)
        }"""
    induce_replacement = """        #[cfg(diag)]
        let t_induce = std::time::Instant::now();
        let mut cursors = if INDUCE {
            if use_flat {
                edge64_config::record_flat();
                match self.induced_flat(ns, n, &thin, &mut stats) {
                    Some((c, stop)) => {
                        #[cfg(diag)]
                        edge64_config::record_census_dict(self.lens.len(), 0, stop, 0, 0);
                        let _ = stop;
                        c
                    }
                    None => {
                        self.flat_failed = true;
                        edge64_config::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                }
            } else if try_e64 {
                match self.induced_compact_e64(ns, n, &thin, &mut stats) {
                    Some((c, long_rules, short_joins)) => {
                        self.e64_active = true;
                        edge64_config::record_compact();
                        #[cfg(diag)]
                        edge64_config::record_census_dict(
                            self.inline16.len(),
                            self.inline16.len(),
                            self.spelling.len(),
                            long_rules,
                            short_joins,
                        );
                        let _ = (long_rules, short_joins);
                        c
                    }
                    None => {
                        let need_fb = self.arena_words(ns, m as usize);
                        if self.edges.len() < need_fb {
                            self.edges.resize(need_fb, 0);
                        }
                        self.spelling.clear();
                        self.induced(ns, n, &thin, &mut stats)
                    }
                }
            } else if use_compact_u32 {
                let res = if cur_mode == edge64_config::MODE_CF_SD {
                    self.induced_compact_u32::<true>(ns, n, &thin, &mut stats)
                } else {
                    self.induced_compact_u32::<false>(ns, n, &thin, &mut stats)
                };
                match res {
                    Some((c, long_rules, short_joins)) => {
                        edge64_config::record_compact();
                        #[cfg(diag)]
                        edge64_config::record_census_dict(
                            self.lens.len(),
                            0,
                            self.spelling.len(),
                            long_rules,
                            short_joins,
                        );
                        let _ = (long_rules, short_joins);
                        c
                    }
                    None => {
                        let need_fb = self.arena_words(ns, m as usize);
                        if self.edges.len() < need_fb {
                            self.edges.resize(need_fb, 0);
                        }
                        self.spelling.clear();
                        self.induced(ns, n, &thin, &mut stats)
                    }
                }
            } else {
                let c = self.induced(ns, n, &thin, &mut stats);
                #[cfg(diag)]
                edge64_config::record_census_dict(
                    self.lens.len(),
                    0,
                    self.spelling.len(),
                    stats.rules,
                    0,
                );
                c
            }
        }"""
    swap(open_rs, induce_anchor, induce_replacement)

    swap(
        open_rs,
        """        stats.bands = self.bands.len();
        // the image order and the arena are dead from here: `edges` is written over them
        #[cfg(test)]
        if self.endpoint.clobber == endpoint::Clobber::AllBeforeWire {
            self.edges.fill(0xA5A5_A5A5);
        }
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);""",
        """        #[cfg(diag)]
        let induce_ns = t_induce.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t_wire = std::time::Instant::now();
        if self.e64_active {
            stats.bands = self.bands64.len();
            if self.edges64.len() < m as usize {
                let add = m as usize - self.edges64.len();
                self.edges64.reserve_exact(add);
                self.edges64.resize(m as usize, 0);
            }
            stats.table_bytes = 8 * m as usize;
            self.predecessor = None;
            wire_fwd_edges64::<CHUNK, STRIDE>(
                out,
                &self.spill,
                heads,
                &self.bands64,
                &cursors,
                &mut self.edges64,
            );
            #[cfg(diag)]
            let wire_ns = t_wire.elapsed().as_nanos() as u64;
            #[cfg(diag)]
            edge64_config::record_diag_stages(0, induce_ns, wire_ns, 0);
            edge64_config::record_caps(
                self.spelling.capacity(),
                self.edges.capacity() * std::mem::size_of::<u32>(),
                self.edges64.capacity() * std::mem::size_of::<u64>(),
                self.inline16.capacity() * INLINE,
            );
            return (stats, mark, 20);
        }
        stats.bands = self.bands.len();
        // the image order and the arena are dead from here: `edges` is written over them
        #[cfg(test)]
        if self.endpoint.clobber == endpoint::Clobber::AllBeforeWire {
            self.edges.fill(0xA5A5_A5A5);
        }
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);""",
    )
    swap(
        open_rs,
        "        (stats, mark, bits)\n    }",
        """        #[cfg(diag)]
        let wire_ns = t_wire.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        edge64_config::record_diag_stages(0, induce_ns, wire_ns, 0);
        edge64_config::record_caps(
            self.spelling.capacity(),
            self.edges.capacity() * std::mem::size_of::<u32>(),
            self.edges64.capacity() * std::mem::size_of::<u64>(),
            self.inline16.capacity() * INLINE,
        );
        (stats, mark, bits)
    }""",
    )
    swap(
        open_rs,
        """        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)""",
        """        #[cfg(diag)]
        let t_c = std::time::Instant::now();
        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        #[cfg(diag)]
        let construct_ns = t_c.elapsed().as_nanos() as u64;
        if self.flat_failed {
            out.clear();
            return None;
        }
        #[cfg(diag)]
        let t_w = std::time::Instant::now();
        self.walk(n, stats.retained, mark, bits, out);
        #[cfg(diag)]
        edge64_config::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);
        Some(stats)""",
    )
    swap(
        open_rs,
        """    /// The walk from the marked row using the constructed dictionary: the block's bytes into `out`
    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        #[cfg(feature = "ideal-construction")]
        let t_walk = std::time::Instant::now();
        if use_lanes {
            lanes::walk(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        } else {
            walk_slices(
                self.predecessor,
                &self.edges[..m],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                out,
            );
        }
        #[cfg(feature = "ideal-construction")]
        crate::ideal::construction::record_walk(
            use_lanes,
            t_walk.elapsed().as_nanos().min(u64::MAX as u128) as u64,
        );
    }""",
        """    /// The walk from the marked row using the constructed dictionary: the block's bytes into `out`
    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        if self.e64_active {
            #[cfg(diag)]
            edge64_walk::census_edges64(&self.edges64[..m]);
            edge64_config::record_e64(m);
            match self.active_mode {
                edge64_config::MODE_E64_4 => edge64_walk::walk_e64_4(
                    &mut self.edges64[..m],
                    &self.spelling,
                    &self.inline16,
                    n,
                    mark,
                    &mut self.arena64,
                    out,
                ),
                edge64_config::MODE_E64_QD4 => edge64_walk::walk_e64_qd4(
                    &mut self.edges64[..m],
                    &self.spelling,
                    &self.inline16,
                    n,
                    mark,
                    &mut self.arena64,
                    out,
                ),
                _ => edge64_walk::walk_e64_qd8(
                    &mut self.edges64[..m],
                    &self.spelling,
                    &self.inline16,
                    n,
                    mark,
                    &mut self.arena64,
                    out,
                ),
            }
            return;
        }
        if self.active_mode == edge64_config::MODE_FT {
            if self.tour.try_walk::<true>(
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
            }
            self.walk_u32::<true>(n, m, mark, bits, out);
        } else {
            self.walk_u32::<false>(n, m, mark, bits, out);
        }
    }

    fn walk_u32<const FLAT_LONG: bool>(
        &mut self,
        n: usize,
        m: usize,
        mark: u32,
        bits: u32,
        out: &mut Vec<u8>,
    ) {
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {
            edge64_config::record_lanes(m);
            lanes::walk::<FLAT_LONG>(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        } else {
            edge64_config::record_fallback();
            walk_slices::<FLAT_LONG>(
                self.predecessor,
                &self.edges[..m],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                out,
            );
        }
    }""",
    )
    swap(
        open_rs,
        """fn walk_slices(
    predecessor: Option<u32>,
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    if let Some(before) = predecessor {
        emit_bidirectional(edges, spelling, inline16, lens, n, mark, before, bits, out);
        return;
    }
    emit(edges, extra, spelling, inline16, lens, n, mark, bits, out);
}""",
        WIRE_FWD_EDGES64
        + """
fn walk_slices<const FLAT_LONG: bool>(
    predecessor: Option<u32>,
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    if let Some(before) = predecessor {
        emit_bidirectional::<FLAT_LONG>(edges, spelling, inline16, lens, n, mark, before, bits, out);
        return;
    }
    emit::<FLAT_LONG>(edges, extra, spelling, inline16, lens, n, mark, bits, out);
}""",
    )
    swap(
        open_rs,
        """fn emit(
    edges: &[u32],""",
        """fn emit<const FLAT_LONG: bool>(
    edges: &[u32],""",
    )
    swap(
        open_rs,
        """        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
        }""",
        """        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
            if FLAT_LONG && at < n {
                out[at] = inline16[code][8];
                at += 1;
            }
        }""",
    )
    swap(
        open_rs,
        """fn emit_bidirectional(
    edges: &[u32],""",
        """fn emit_bidirectional<const FLAT_LONG: bool>(
    edges: &[u32],""",
    )
    swap(
        open_rs,
        """            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
        }""",
        """            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
            if FLAT_LONG && lf == LONG && lo < hi {
                out[lo] = inline[cf][8];
                lo += 1;
            }
        }""",
    )
    swap(
        open_rs,
        """            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;""",
        """            if FLAT_LONG && lb == LONG {
                let word = long_word(&inline[cb], spelling);
                if hi > lo {
                    hi -= 1;
                    out[hi] = inline[cb][8];
                }
                let take = word.len().min(hi - lo);
                out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
                hi -= take;
            } else {
                let word = if lb == LONG {
                    long_word(&inline[cb], spelling)
                } else {
                    &inline[cb][..usize::from(lb)]
                };
                let take = word.len().min(hi - lo);
                out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
                hi -= take;
            }""",
    )
    with open_rs.open("a", encoding="utf-8") as f:
        f.write("\npub(crate) mod edge64_config;\npub(crate) mod edge64_walk;\n")

    # 6. Export configuration & stats in lib.rs
    with (src / "lib.rs").open("a", encoding="utf-8") as f:
        f.write(
            "\npub fn edge64_configure(mode: &str) { "
            "open::edge64_config::configure(open::edge64_config::parse_mode(mode)); }\n"
            "pub use open::edge64_config::{stats as edge64_stats, "
            "diag_stats as edge64_diag_stats};\n"
        )

    # 7. Diagnostic-only per-thread schedstat hooks (NEVER in timed binary)
    if diag:
        par = src / "parallel.rs"
        swap(
            par,
            ".spawn(move || work(&shared, &job_rx))",
            """.spawn(move || {
                        let _t0 = crate::open::edge64_config::read_thread_schedstat();
                        work(&shared, &job_rx);
                        crate::open::edge64_config::record_thread_exit(1, _t0);
                    })""",
        )
        swap(
            par,
            ".spawn(move || scanner(&sh, in_rx, job_tx))",
            """.spawn(move || {
                    let _t0 = crate::open::edge64_config::read_thread_schedstat();
                    scanner(&sh, in_rx, job_tx);
                    crate::open::edge64_config::record_thread_exit(0, _t0);
                })""",
        )
        pool = src / "pooled.rs"
        swap(
            pool,
            """                s.spawn(move || {
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    v
                })""",
            """                s.spawn(move || {
                    let _t0 = crate::open::edge64_config::read_thread_schedstat();
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    crate::open::edge64_config::record_thread_exit(2, _t0);
                    v
                })""",
        )
        swap(
            pool,
            "s.spawn(move || pool_ref.worker(k, worker));",
            """s.spawn(move || {
                let _t0 = crate::open::edge64_config::read_thread_schedstat();
                pool_ref.worker(k, worker);
                crate::open::edge64_config::record_thread_exit(1, _t0);
            });""",
        )


def build_variant(
    name: str, src: Path, extra_cfg: list[str], extra_bin: tuple[str, Path] | None = None
) -> None:
    """Compile a scratch `mibz2` rlib and driver binary (plus optional helper binary)."""
    lib = BASE / f"libmibz2_{name}.rlib"
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            *extra_cfg,
            "--crate-type=rlib",
            "--crate-name=mibz2",
            src / "lib.rs",
            "-o",
            lib,
        ]
    )
    out_bin = BIN / name
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            "-Clto=fat",
            *extra_cfg,
            "--extern",
            f"mibz2={lib}",
            HERE / "driver.rs",
            "-o",
            out_bin,
        ]
    )
    if extra_bin is not None:
        bname, bsrc = extra_bin
        call(
            [
                "rustc",
                *COMMON_FLAGS,
                "-Clto=fat",
                *extra_cfg,
                "--extern",
                f"mibz2={lib}",
                bsrc,
                "-o",
                BIN / bname,
            ]
        )


def sha256(p: Path) -> str:
    """Return lowercase hex SHA-256 of `p`."""
    return hashlib.sha256(p.read_bytes()).hexdigest()


def main() -> None:
    """Build stock, edge64, diag, and test_edge binaries in `target/edge64-flat/`."""
    import sys

    targets = set(sys.argv[1:]) if len(sys.argv) > 1 else {"stock", "edge64", "diag"}
    BASE.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)

    if "stock" in targets:
        stock_src = BASE / "stock_src"
        if stock_src.exists():
            shutil.rmtree(stock_src)
        shutil.copytree(ROOT / "src", stock_src)
        build_variant("stock", stock_src, [])

    if "edge64" in targets:
        ov_src = BASE / "overlay_src"
        if ov_src.exists():
            shutil.rmtree(ov_src)
        shutil.copytree(ROOT / "src", ov_src)
        patch_overlay(ov_src, diag=False)
        build_variant("edge64", ov_src, ["--cfg", "overlay"], ("test_edge", HERE / "test_edge.rs"))

    if "diag" in targets:
        diag_src = BASE / "diag_src"
        if diag_src.exists():
            shutil.rmtree(diag_src)
        shutil.copytree(ROOT / "src", diag_src)
        patch_overlay(diag_src, diag=True)
        build_variant("diag", diag_src, ["--cfg", "overlay", "--cfg", "diag"])

    for b in ("stock", "edge64", "diag", "test_edge"):
        p = BIN / b
        if p.exists():
            print(f"BUILT {b:10s} {p.stat().st_size:>10d} B  sha256={sha256(p)[:16]}")


if __name__ == "__main__":
    main()
