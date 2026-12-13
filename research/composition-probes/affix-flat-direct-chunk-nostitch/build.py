"""Isolated scratch-directory builder for `affix-flat-direct-chunk-nostitch`.

Builds monomorphized, zero-runtime-dispatch binaries outside repository `src/`.
"""

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = ROOT / "target" / "affix-nostitch" / "build"
BIN = ROOT / "target" / "affix-nostitch" / "bin"
FT_REF_DIR = ROOT / "research" / "composition-probes" / "flat-spelling-tour-factorial"

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-Cdebuginfo=line-tables-only",
    "--cfg",
    'feature="pooled-division"',
]

# Arm specifications: (induce_mode, short_dedup, ds_mode, N, Q, SLICE, census)
# induce_mode in {"stock", "affix", "cflat"}; ds_mode in {"none", "v1", "v2"}
ARMS = {
    "stock": None,
    "ft_ref": "ft_ref",
    "af": ("affix", False, "none", 64, 64, 8192, False),
    "af_sd": ("affix", True, "none", 64, 64, 8192, False),
    "ds": ("stock", False, "v1", 64, 64, 8192, False),
    "af_ds": ("affix", False, "v1", 64, 64, 8192, False),
    "af_sd_ds": ("affix", True, "v1", 64, 64, 8192, False),
    "af_ds_q32": ("affix", False, "v1", 64, 32, 8192, False),
    "af_ds_s16": ("affix", False, "v1", 64, 64, 16384, False),
    "af_ds_n32": ("affix", False, "v1", 32, 64, 8192, False),
    "census": ("affix", False, "v1", 64, 64, 8192, True),
    "census_sd": ("affix", True, "v1", 64, 64, 8192, True),
    # Rescue A (CompactFlat: 16B-node Flat + L2-resident LONG dedup/compaction, stock format)
    "cf": ("cflat", False, "none", 64, 64, 8192, False),
    "cf_sd": ("cflat", True, "none", 64, 64, 8192, False),
    "cf_census": ("cflat", True, "none", 64, 64, 8192, True),
    # Rescue B (DirectSlice v2: padded Q=512/1024 L1-epoch, local slice borrow, coarse slices)
    "ds2": ("stock", False, "v2", 32, 512, 32768, False),
    "ds2_q1024": ("stock", False, "v2", 32, 1024, 32768, False),
    "ds2_s16": ("stock", False, "v2", 32, 512, 16384, False),
    "cf_ds2": ("cflat", False, "v2", 32, 512, 32768, False),
    "cf_sd_ds2": ("cflat", True, "v2", 32, 512, 32768, False),
    "cf_ds2_q1024": ("cflat", False, "v2", 32, 1024, 32768, False),
}


def call(args):
    """Run a subprocess command and raise on failure."""
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str, expected: int = 1) -> None:
    """Replace exact substring occurrences in a source file."""
    text = path.read_text(encoding="utf-8")
    n = text.count(old)
    if n != expected:
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.120}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def patch_affix_and_ds(src: Path, spec) -> None:
    """Patch a scratch copy of src/ for the given arm specification."""
    induce_mode, short_dedup, ds_mode, anchors, quantum, slice_bytes, census = spec
    use_affix = induce_mode == "affix"
    use_cflat = induce_mode == "cflat"
    use_ds = ds_mode != "none"
    sd_bool = "true" if short_dedup else "false"
    census_bool = "true" if census else "false"
    q_pad = quantum + 16

    # 1. Copy safe modules into scratch src copy
    ep_dir = src / "open" / "endpoint"
    ep_dir.mkdir(exist_ok=True)
    shutil.copy(HERE / "affix_flat.rs", ep_dir / "affix_flat.rs")
    shutil.copy(HERE / "compact_flat.rs", ep_dir / "compact_flat.rs")
    shutil.copy(HERE / "direct_slice.rs", src / "open" / "direct_slice.rs")

    # 2. Wire `pub mod affix_flat;` and `pub mod compact_flat;` into open/endpoint.rs (after inner doc comments)
    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8") + "\npub mod affix_flat;\npub mod compact_flat;\n",
        encoding="utf-8",
    )

    # 3. Make `open` pub in lib.rs for telemetry/stats access and wire `invert_runs_direct_rle`
    lib_rs = src / "lib.rs"
    swap(lib_rs, "mod open;", "pub mod open;")
    # Make open::endpoint and open::direct_slice pub in open.rs
    open_rs = src / "open.rs"
    swap(open_rs, "mod endpoint;", "pub mod endpoint;\npub mod direct_slice;")

    # 4. Patch InverseBwt trait in src/bwt.rs with default `invert_runs_direct_rle`
    bwt_rs = src / "bwt.rs"
    swap(
        bwt_rs,
        """    fn invert_runs(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> bool {
        let _ = (r, n, orig_ptr, out, k);""",
        """    fn invert_runs_direct_rle(
        &mut self,
        _runs: &crate::runs::Runs,
        _n: usize,
        _orig_ptr: u32,
        _stage: &mut Vec<u8>,
        _out: &mut Vec<u8>,
        _outq_in_out: bool,
        _k: crate::Kernels,
    ) -> Option<Result<u32, crate::ErrorKind>> {
        None
    }

    fn invert_runs(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> bool {
        let _ = (r, n, orig_ptr, out, k);""",
    )

    # 5. Wire `invert_runs_direct_rle` into `decode_block` and `decode_owned` in src/lib.rs
    if use_ds:
        swap(
            lib_rs,
            """        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);
        #[cfg(feature = "trace")]
        trace::mark(trace::Kind::InvertEnd, trace::NONE);
        if done {
            #[cfg(any(test, feature = "trace"))]
            s.record_allocation(
                if s.inverse.took_cells() {
                    trace::OutputRoute::Cells
                } else {
                    trace::OutputRoute::Runs
                },
                n,
                b.max_len,
                k,
            );
            return finish(&s.ll, b.crc, k, out);
        }""",
            """        if let Some(res) = s.inverse.invert_runs_direct_rle(
            &s.runs, n, b.orig_ptr, &mut s.ll, out, false, k,
        ) {
            let computed = res?;
            if computed != b.crc {
                return Err(ErrorKind::BlockCrc {
                    stored: b.crc,
                    computed,
                });
            }
            return Ok(computed);
        }
        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);
        #[cfg(feature = "trace")]
        trace::mark(trace::Kind::InvertEnd, trace::NONE);
        if done {
            return finish(&s.ll, b.crc, k, out);
        }""",
        )
        swap(
            lib_rs,
            """        let mut out = take(n, std::mem::take(&mut b.syms));
        #[cfg(feature = "trace")]
        trace::mark_sized(
            trace::Kind::InvertStart,
            trace::NONE,
            n as u64,
            trace::UNREAD,
        );
        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);""",
            """        let mut out = take(n, std::mem::take(&mut b.syms));
        if let Some(res) = s.inverse.invert_runs_direct_rle(
            &s.runs, n, orig_ptr, &mut s.ll, &mut out, true, k,
        ) {
            let computed = res?;
            if computed != crc {
                return Err(ErrorKind::BlockCrc {
                    stored: crc,
                    computed,
                });
            }
            return Ok(out);
        }
        #[cfg(feature = "trace")]
        trace::mark_sized(
            trace::Kind::InvertStart,
            trace::NONE,
            n as u64,
            trace::UNREAD,
        );
        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);""",
        )

    # 6. Patch `lanes.rs` if AffixFlat is enabled (to handle AFFIX_LONG_BIT + 8-byte suffix)
    lanes = src / "open" / "lanes.rs"
    if use_affix:
        swap(
            lanes,
            "use super::{emit, long_word, repeat, INLINE, LONG};",
            "use super::endpoint::affix_flat::{affix_base, AFFIX_LONG_BIT};\nuse super::{emit, long_word, repeat, INLINE, LONG};",
        )
        swap(
            lanes,
            """        if len != LONG && o <= SLAB - INLINE {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            lane.off = (o + usize::from(len)) as u16;
        } else {
            self.spill_word(lane, code, len);
        }""",
            """        if len < AFFIX_LONG_BIT && o <= SLAB - INLINE {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            lane.off = (o + usize::from(len)) as u16;
        } else {
            self.spill_word(lane, code, len);
        }""",
        )
        swap(
            lanes,
            """    fn spill_word(&mut self, lane: &mut Lane, code: usize, len: u8) {
        let mut word = if len == LONG {
            long_word(&self.inline[code], self.spelling)
        } else {
            &self.inline[code][..usize::from(len)]
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }""",
            """    fn spill_slice(&mut self, lane: &mut Lane, mut word: &[u8]) {
        while !word.is_empty() {
            let o = usize::from(lane.off);
            let take = word.len().min(SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB && !self.flush_full_chunk(lane) {
                return;
            }
        }
    }

    fn spill_word(&mut self, lane: &mut Lane, code: usize, len: u8) {
        if len == LONG {
            let word = long_word(&self.inline[code], self.spelling);
            self.spill_slice(lane, word);
        } else if len >= AFFIX_LONG_BIT {
            let base = affix_base(&self.inline[code], self.spelling);
            self.spill_slice(lane, base);
            if self.bad {
                return;
            }
            let slen = usize::from(len & 0x7F);
            if slen > 0 {
                let suf = self.inline[code];
                self.spill_slice(lane, &suf[8..8 + slen]);
            }
        } else {
            let short = self.inline[code];
            self.spill_slice(lane, &short[..usize::from(len)]);
        }
    }""",
        )
        swap(
            lanes,
            """                if len != LONG && o <= SLAB - INLINE {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {""",
            """                if len < AFFIX_LONG_BIT && o <= SLAB - INLINE {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len >= AFFIX_LONG_BIT {
                    let (word, slen) = if len == LONG {
                        (long_word(&inline[code], spelling), 0usize)
                    } else {
                        (affix_base(&inline[code], spelling), usize::from(len & 0x7F))
                    };
                    let wlen = word.len() + slen;
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + word.len()].copy_from_slice(word);
                        if slen > 0 {
                            lanes[i].slab[o + word.len()..o + wlen]
                                .copy_from_slice(&inline[code][8..8 + slen]);
                        }
                        off[i] = o + wlen;
                    } else {""",
        )

    # 7. Patch `open.rs`: Kernel fields, AffixFlat / CompactFlat induce, emit, DirectSlice
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        "    lanes: lanes::Arena,\n    affix: endpoint::affix_flat::AffixScratch,\n    cflat: endpoint::compact_flat::CompactFlatScratch,\n    spans: direct_slice::SpanPlan,\n    affix_active: bool,",
    )
    if use_cflat:
        swap(
            open_rs,
            """        let mut cursors = if INDUCE {
            #[cfg(feature = "a6b-endpoint-redesign")]
            if use_redesign {
                self.induced_redesigned(ns, n, &first, &mut write, &thin, &mut stats)
            } else {
                self.induced(ns, n, &thin, &mut stats)
            }
            #[cfg(not(feature = "a6b-endpoint-redesign"))]
            self.induced(ns, n, &thin, &mut stats)
        }""",
            f"""        let mut cursors = if INDUCE {{
            if let Some(c) = self.induced_compact_flat::<{sd_bool}, {census_bool}>(ns, n, &thin, &mut stats) {{
                c
            }} else {{
                self.spelling.clear();
                self.bands.clear();
                self.induced(ns, n, &thin, &mut stats)
            }}
        }}""",
        )
    if use_affix:
        swap(
            open_rs,
            """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
            """        let need = if INDUCE {
            self.arena_words_affix(ns, m as usize)
        } else {
            4 * ns
        };""",
        )
        swap(
            open_rs,
            """        let mut cursors = if INDUCE {
            #[cfg(feature = "a6b-endpoint-redesign")]
            if use_redesign {
                self.induced_redesigned(ns, n, &first, &mut write, &thin, &mut stats)
            } else {
                self.induced(ns, n, &thin, &mut stats)
            }
            #[cfg(not(feature = "a6b-endpoint-redesign"))]
            self.induced(ns, n, &thin, &mut stats)
        }""",
            f"""        self.affix_active = false;
        let mut cursors = if INDUCE {{
            if let Some(c) = self.induced_affix::<{sd_bool}, {census_bool}>(ns, n, &thin, &mut stats) {{
                self.affix_active = true;
                c
            }} else {{
                let need2 = self.arena_words(ns, m as usize);
                if self.edges.len() < need2 {{
                    self.edges.resize(need2, 0);
                }}
                self.spelling.clear();
                self.bands.clear();
                self.induced(ns, n, &thin, &mut stats)
            }}
        }}""",
        )
        # Update emit() and emit_bidirectional() for AFFIX_LONG_BIT
        swap(
            open_rs,
            """        let len = lens[code];
        if len != LONG {
            // `at < n` here, so the copy ends within `n + 16`
            out[at..at + INLINE].copy_from_slice(&inline16[code]);
            at += usize::from(len);
        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
        }""",
            """        let len = lens[code];
        if len < endpoint::affix_flat::AFFIX_LONG_BIT {
            out[at..at + INLINE].copy_from_slice(&inline16[code]);
            at += usize::from(len);
        } else if len == LONG {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
        } else {
            let base = endpoint::affix_flat::affix_base(&inline16[code], spelling);
            let take = base.len().min(n - at);
            out[at..at + take].copy_from_slice(&base[..take]);
            at += take;
            let slen = usize::from(len & 0x7F);
            if slen > 0 && at < n {
                let st = slen.min(n - at);
                out[at..at + st].copy_from_slice(&inline16[code][8..8 + st]);
                at += st;
            }
        }""",
        )
        swap(
            open_rs,
            """        let lf = lens[cf];
        if lf != LONG && hi - lo >= INLINE {
            out[lo..lo + INLINE].copy_from_slice(&inline[cf]);
            lo += usize::from(lf);
        } else {
            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
        }""",
            """        let lf = lens[cf];
        if lf < endpoint::affix_flat::AFFIX_LONG_BIT && hi - lo >= INLINE {
            out[lo..lo + INLINE].copy_from_slice(&inline[cf]);
            lo += usize::from(lf);
        } else if lf >= endpoint::affix_flat::AFFIX_LONG_BIT && lf != LONG {
            let base = endpoint::affix_flat::affix_base(&inline[cf], spelling);
            let take = base.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&base[..take]);
            lo += take;
            let slen = usize::from(lf & 0x7F);
            if slen > 0 && lo < hi {
                let st = slen.min(hi - lo);
                out[lo..lo + st].copy_from_slice(&inline[cf][8..8 + st]);
                lo += st;
            }
        } else {
            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
        }""",
        )
        swap(
            open_rs,
            """        let lb = lens[cb];
        if lb != LONG && hi - lo >= INLINE {
            let shifted = u128::from_le_bytes(inline[cb]) << (8 * (INLINE - usize::from(lb)));
            out[hi - INLINE..hi].copy_from_slice(&shifted.to_le_bytes());
            hi -= usize::from(lb);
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
            """        let lb = lens[cb];
        if lb < endpoint::affix_flat::AFFIX_LONG_BIT && hi - lo >= INLINE {
            let shifted = u128::from_le_bytes(inline[cb]) << (8 * (INLINE - usize::from(lb)));
            out[hi - INLINE..hi].copy_from_slice(&shifted.to_le_bytes());
            hi -= usize::from(lb);
        } else if lb >= endpoint::affix_flat::AFFIX_LONG_BIT && lb != LONG {
            let base = endpoint::affix_flat::affix_base(&inline[cb], spelling);
            let slen = usize::from(lb & 0x7F);
            let mut rem = hi - lo;
            if slen > 0 && rem > 0 {
                let st = slen.min(rem);
                out[hi - st..hi].copy_from_slice(&inline[cb][8 + slen - st..8 + slen]);
                hi -= st;
                rem -= st;
            }
            if rem > 0 {
                let bt = base.len().min(rem);
                out[hi - bt..hi].copy_from_slice(&base[base.len() - bt..]);
                hi -= bt;
            }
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

    # 8. Wire `invert_runs_direct_rle` into `OpenCells` in `open.rs`
    if use_ds:
        swap(
            open_rs,
            """    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {""",
            f"""    fn invert_runs_direct_rle(
        &mut self,
        r: &Runs,
        n: usize,
        p: u32,
        stage: &mut Vec<u8>,
        out: &mut Vec<u8>,
        outq_in_out: bool,
        k: Kernels,
    ) -> Option<Result<u32, crate::ErrorKind>> {{
        let recs = r.records();
        let cap = Self::cap(recs.len(), n, p)?;
        if cap.m != u32::MAX
            && !crate::cells::lazy_counts_admit(recs.len(), n)
            && !within_cap(recs, p, LIMIT, cap)
        {{
            return None;
        }}
        let (stats, mark, bits) = if outq_in_out {{
            self.open.construct_and_record::<true, true>(
                recs,
                records_injective(recs),
                n as u32,
                p,
                LIMIT,
                cap,
                out,
            )?
        }} else {{
            self.open.construct_and_record::<true, true>(
                recs,
                records_injective(recs),
                n as u32,
                p,
                LIMIT,
                cap,
                stage,
            )?
        }};
        let m = stats.retained;
        let can_ds = self.open.predecessor.is_none()
            && self.open.extra.is_empty()
            && lanes::fits(false, self.open.lens.len(), m as u32, bits);
        if can_ds {{
            let ok = {
                f'''self.open.spans.try_walk_v2::<{anchors}, {quantum}, {q_pad}, {slice_bytes}>(
                    &mut self.open.edges[..m],
                    mark,
                    bits,
                    &self.open.inline16,
                    &self.open.lens,
                    &self.open.spelling,
                    n,
                    stage,
                )'''
                if ds_mode == "v2"
                else f'''if self.open.affix_active {{
                self.open.spans.try_walk::<true, {anchors}, {quantum}, {slice_bytes}>(
                    &mut self.open.edges[..m],
                    mark,
                    bits,
                    &self.open.inline16,
                    &self.open.lens,
                    &self.open.spelling,
                    n,
                    stage,
                )
            }} else {{
                self.open.spans.try_walk::<false, {anchors}, {quantum}, {slice_bytes}>(
                    &mut self.open.edges[..m],
                    mark,
                    bits,
                    &self.open.inline16,
                    &self.open.lens,
                    &self.open.spelling,
                    n,
                    stage,
                )
            }}'''
            };
            if ok {{
                if outq_in_out {{
                    out.clear();
                }}
                return Some(self.open.spans.unrle_append_with_crc(stage, out, n, k));
            }}
        }}
        // Clean fallback on ineligible/malformed graph without redoing construction
        self.open.walk(n, m, mark, bits, stage);
        if outq_in_out {{
            out.clear();
        }}
        let start = out.len();
        if let Err(e) = crate::rle::unrle(stage, out, k) {{
            return Some(Err(e));
        }}
        Some(Ok(crate::crc::crc32(&out[start..], k)))
    }}

    fn invert_runs(&mut self, r: &Runs, n: usize, p: u32, out: &mut Vec<u8>, k: Kernels) -> bool {{""",
        )

    _ = (use_affix, use_cflat, use_ds, q_pad)


def build_ft_ref() -> None:
    """Build the original Flat x Tour reference binary using flat-spelling-tour-factorial's patcher."""
    sys.path.insert(0, str(FT_REF_DIR))
    import build as ft_build  # type: ignore

    arm_dir = BASE / "ft_ref"
    if arm_dir.exists():
        shutil.rmtree(arm_dir)
    arm_dir.mkdir(parents=True)
    src = arm_dir / "src"
    shutil.copytree(ROOT / "src", src)
    ft_build.patch_overlay(src, diag=False)

    rlib = arm_dir / "libmibz2.rlib"
    call(
        [
            "rustc",
            "--crate-name=mibz2",
            "--crate-type=rlib",
            *COMMON_FLAGS,
            str(src / "lib.rs"),
            "-o",
            str(rlib),
        ]
    )
    BIN.mkdir(parents=True, exist_ok=True)
    call(
        [
            "rustc",
            "--edition=2021",
            "-Copt-level=3",
            "-Ccodegen-units=1",
            "-Clto=fat",
            "--cfg",
            "ft_ref_arm",
            str(HERE / "driver.rs"),
            "--extern",
            f"mibz2={rlib}",
            "-o",
            str(BIN / "driver_ft_ref"),
        ]
    )


def build_arm(name: str, with_edge_test: bool = False) -> None:
    """Build the monomorphized driver and optional edge test binary for an arm."""
    if name == "ft_ref":
        build_ft_ref()
        return

    spec = ARMS[name]
    arm_dir = BASE / name
    if arm_dir.exists():
        shutil.rmtree(arm_dir)
    arm_dir.mkdir(parents=True)
    src = arm_dir / "src"
    shutil.copytree(ROOT / "src", src)

    extra_driver_flags = []
    if spec is not None:
        patch_affix_and_ds(src, spec)
        extra_driver_flags = ["--cfg", "overlay_stats"]

    rlib = arm_dir / "libmibz2.rlib"
    call(
        [
            "rustc",
            "--crate-name=mibz2",
            "--crate-type=rlib",
            *COMMON_FLAGS,
            str(src / "lib.rs"),
            "-o",
            str(rlib),
        ]
    )
    BIN.mkdir(parents=True, exist_ok=True)
    lto_flags = [] if (spec is not None and spec[6]) else ["-Clto=fat"]
    call(
        [
            "rustc",
            "--edition=2021",
            "-Copt-level=3",
            "-Ccodegen-units=1",
            *lto_flags,
            *extra_driver_flags,
            str(HERE / "driver.rs"),
            "--extern",
            f"mibz2={rlib}",
            "-o",
            str(BIN / f"driver_{name}"),
        ]
    )
    if with_edge_test:
        call(
            [
                "rustc",
                "--edition=2021",
                "-Copt-level=3",
                "-Ccodegen-units=1",
                str(HERE / "test_edge.rs"),
                "--extern",
                f"mibz2={rlib}",
                "-o",
                str(BIN / f"test_edge_{name}"),
            ]
        )


def main():
    """Parse CLI arguments and build requested arms."""
    args = sys.argv[1:]
    with_edge = "--edge" in args
    names = [a for a in args if a != "--edge"]
    if not names or names == ["all"]:
        names = [
            "stock",
            "ft_ref",
            "af",
            "af_sd",
            "ds",
            "af_ds",
            "af_sd_ds",
            "af_ds_q32",
            "af_ds_s16",
            "af_ds_n32",
            "census",
            "census_sd",
        ]
    for name in names:
        if name not in ARMS:
            raise SystemExit(f"unknown arm: {name}")
        build_arm(name, with_edge_test=with_edge)


if __name__ == "__main__":
    main()
